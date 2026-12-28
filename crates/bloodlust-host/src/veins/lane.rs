//! One connection that carries bytes from a server into a file.

use std::fs::File;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use bloodlust_link::protocol::{Answer, Cipher, End, Request, Trouble, TroubleKind};
use tokio::sync::watch;
use tokio::task::{JoinHandle, spawn_blocking};
use tokio::time::{Instant, sleep_until};

use super::Shared;
use super::buffer::{Buffers, SMALLEST};
use super::disk;
use super::limit::Share;
use super::reins::Reins;
use super::source::{Page, Source};
use crate::http::{Part, Reply};
use crate::trouble::{self, Result, unwanted};

/// Bytes are written when they have waited this long, however few they are.
const WAIT: Duration = Duration::from_millis(100);
/// A lane that fills its buffer faster than this gets one that is twice as large.
const RUSH: Duration = Duration::from_millis(20);

/// The order that made the lane.
pub(super) struct Draw {
    pub(super) request: Request,
    pub(super) from: u64,
    pub(super) until: Option<u64>,
    pub(super) to: u64,
    pub(super) size: Option<u64>,
    pub(super) whole: bool,
    pub(super) cipher: Option<Cipher>,
}

pub(super) struct Lane {
    pub(super) shared: Arc<Shared>,
    pub(super) flow: u64,
    pub(super) id: u64,
    pub(super) reins: Arc<Reins>,
    pub(super) share: Share,
    /// The open file, as soon as there is one.
    pub(super) file: watch::Receiver<Option<Arc<File>>>,
}

/// Why a lane has ended.
pub(super) enum Stop {
    End(End),
    /// The file cannot be written, by no lane.
    Disk(Trouble),
}

impl Lane {
    pub(super) async fn run(mut self, draw: Draw) -> Stop {
        let reins = Arc::clone(&self.reins);
        let begun = tokio::select! {
            begun = self.begin(&draw) => begun,
            () = reins.done() => return Stop::End(End::Halted),
        };
        match begun {
            Ok((file, source)) => self.pump(file, source, draw.to).await,
            Err(trouble) => Stop::End(End::Failed(trouble)),
        }
    }

    /// Asks the server, checks the answer and waits for the file.
    async fn begin(&mut self, draw: &Draw) -> Result<(Arc<File>, Source)> {
        let part = if draw.whole {
            Part::All
        } else {
            Part::From(draw.from, draw.until)
        };
        let http = &self.shared.http;
        let reply = http.ask(&draw.request, part).await?;
        check(draw, &reply)?;
        let Reply { answer, body, .. } = reply;
        let until = draw.until.or(draw.size).or(answer.size);
        if let Some(until) = until
            && draw.cipher.is_none()
        {
            self.reins.trim(until);
        }
        let left = until.map(|until| until.saturating_sub(draw.from));
        let patience = http.patience();
        let source = Source::new(
            body,
            left,
            self.share.clone(),
            patience,
            draw.cipher.as_ref(),
        )?;
        let open = self.file.wait_for(Option::is_some).await;
        let Some(file) = open.ok().and_then(|file| file.clone()) else {
            // It could not be opened, and all lanes are about to be told.
            return std::future::pending().await;
        };
        self.shared.began(self.flow, self.id, answer);
        Ok((file, source))
    }

    /// Fills one page while the one before is written, until there is nothing more to do.
    async fn pump(&self, file: Arc<File>, mut source: Source, mut place: u64) -> Stop {
        let mut pages = Pages::new(&self.shared.buffers);
        let mut writing: Option<Writing> = None;
        // How the lane ends, as soon as nothing more is read.
        let mut over: Option<End> = None;
        loop {
            let room = self.reins.room();
            if over.is_none() && pages.page.filled as u64 >= room {
                over = Some(End::Full);
            } else if over.is_none() && self.reins.is_halted() {
                over = Some(End::Halted);
            }
            if writing.is_none() {
                let full = source.is_full(&pages.page);
                if pages.page.filled > 0
                    && (over.is_some() || full || pages.page.since.elapsed() >= WAIT)
                {
                    // A trim may have made it fewer since they were read.
                    let count = self.reins.claim(pages.page.filled);
                    writing = Some(write(&file, pages.turn(full), count, place));
                    place += count as u64;
                } else if let Some(over) = over {
                    if over == End::Full {
                        tokio::spawn(source.into_body().drain());
                    }
                    return Stop::End(over);
                }
            }
            let most = room.saturating_sub(pages.page.filled as u64);
            tokio::select! {
                biased;
                () = self.reins.pulled() => {}
                written = async { writing.as_mut()?.await.ok() }, if writing.is_some() => {
                    writing = None;
                    // The thread that writes cannot panic, so there is always an answer.
                    if let Some((bytes, count, done)) = written {
                        pages.give_back(bytes);
                        if let Err(error) = done {
                            return Stop::Disk(trouble::disk(&error));
                        }
                        self.reins.wrote(count);
                    }
                }
                () = sleep_until(pages.page.since + WAIT),
                    if writing.is_none() && pages.page.filled > 0 => {}
                filled = source.fill(&mut pages.page, most),
                    if over.is_none() && !source.is_full(&pages.page) =>
                {
                    match filled {
                        Ok(false) => {}
                        Ok(true) => over = Some(End::Full),
                        Err(trouble) => over = Some(End::Failed(trouble)),
                    }
                }
            }
        }
    }
}

type Writing = JoinHandle<(Vec<u8>, usize, io::Result<()>)>;

fn write(file: &Arc<File>, bytes: Vec<u8>, count: usize, place: u64) -> Writing {
    let file = Arc::clone(file);
    spawn_blocking(move || {
        let done = disk::write_at(&file, bytes.get(..count).unwrap_or_default(), place);
        (bytes, count, done)
    })
}

/// The page that is read into, and how large the next one is.
struct Pages<'a> {
    buffers: &'a Buffers,
    page: Page,
    size: usize,
}

impl<'a> Pages<'a> {
    fn new(buffers: &'a Buffers) -> Self {
        Self {
            buffers,
            page: Page {
                bytes: buffers.take(SMALLEST),
                filled: 0,
                since: Instant::now(),
            },
            size: SMALLEST,
        }
    }

    /// Hands the bytes of the page over and begins the next.
    fn turn(&mut self, full: bool) -> Vec<u8> {
        if full && self.page.since.elapsed() < RUSH {
            self.size = self.page.bytes.len() * 2;
        } else if self.page.filled < self.page.bytes.len() / 4 {
            self.size = self.page.bytes.len() / 2;
        }
        self.page.filled = 0;
        std::mem::replace(&mut self.page.bytes, self.buffers.take(self.size))
    }

    fn give_back(&self, bytes: Vec<u8>) {
        self.buffers.give_back(bytes);
    }
}

impl Drop for Pages<'_> {
    fn drop(&mut self) {
        self.buffers.give_back(std::mem::take(&mut self.page.bytes));
    }
}

/// Is this answer the file that is wanted, from the right byte on?
fn check(draw: &Draw, reply: &Reply) -> Result<()> {
    let answer = &reply.answer;
    let changed = |why: String| Err(unwanted(TroubleKind::Changed, why, answer.clone()));
    reply.can_be_read()?;
    match (draw.whole, answer.status) {
        (true, 200 | 203) | (false, 206) => {}
        (false, 200) => return changed("the server sent all of it instead of a part".into()),
        (_, status) => {
            let detail = format!("HTTP {status}");
            return Err(unwanted(TroubleKind::Status, detail, answer.clone()));
        }
    }
    if let Some(why) = differs(&draw.request.same_as, answer) {
        return changed(why);
    }
    if let (Some(wanted), Some(size)) = (draw.size, answer.size)
        && wanted != size
    {
        return changed(format!("it has {size} bytes and not {wanted}"));
    }
    if draw.whole {
        return Ok(());
    }
    match reply.span {
        None => changed("the server sent a part and did not say which".into()),
        Some(span) if span.from != draw.from => changed(format!(
            "the server sent bytes from {} and not from {}",
            span.from, draw.from
        )),
        Some(span)
            if reply
                .body
                .length()
                .is_some_and(|length| length != span.until - span.from) =>
        {
            changed("the server sent another number of bytes than it said".into())
        }
        Some(_) => Ok(()),
    }
}

/// Servers may ignore `If-Range`, so what they say is compared as well.
fn differs(same_as: &str, answer: &Answer) -> Option<String> {
    let now = if same_as.is_empty() {
        return None;
    } else if same_as.starts_with('"') {
        // Some servers call a tag weak only because they could have packed the file.
        answer.etag.strip_prefix("W/").unwrap_or(&answer.etag)
    } else {
        &answer.modified
    };
    (!now.is_empty() && now != same_as).then(|| format!("it was {same_as} and is {now} now"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How large the next page is after one with so many bytes in it, which came in this time.
    fn next(pages: &mut Pages<'_>, filled: usize, took: Duration) -> usize {
        pages.page.filled = filled;
        pages.page.since = Instant::now() - took;
        let full = filled == pages.page.bytes.len();
        let bytes = pages.turn(full);
        pages.give_back(bytes);
        pages.page.bytes.len()
    }

    #[tokio::test(start_paused = true)]
    async fn only_a_fast_lane_has_large_pages_and_only_as_long_as_it_fills_them() {
        let buffers = Buffers::default();
        let mut pages = Pages::new(&buffers);
        let (fast, slow) = (RUSH / 2, RUSH);
        assert_eq!(next(&mut pages, SMALLEST, slow), SMALLEST);
        assert_eq!(next(&mut pages, SMALLEST, fast), SMALLEST * 2);
        assert_eq!(next(&mut pages, SMALLEST * 2, fast), SMALLEST * 4);
        // A page that is not full tells nothing about the speed.
        assert_eq!(next(&mut pages, SMALLEST * 2, fast), SMALLEST * 4);
        assert_eq!(next(&mut pages, SMALLEST - 1, slow), SMALLEST * 2);
        assert_eq!(next(&mut pages, 1, slow), SMALLEST);
        assert_eq!(next(&mut pages, 1, slow), SMALLEST);
    }
}
