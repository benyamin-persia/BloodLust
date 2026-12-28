//! Where the bytes of a lane come from: the body of an answer, slowed down by the limits, and
//! deciphered where it has to be.

use std::time::Duration;

use bloodlust_link::protocol::{Cipher, TroubleKind};
use tokio::time::{Instant, sleep_until, timeout_at};

use super::cipher::{Decipher, MARGIN};
use super::limit::Share;
use crate::http::Body;
use crate::trouble::{Result, trouble};

/// A buffer and what is in it.
#[derive(Debug)]
pub(super) struct Page {
    pub(super) bytes: Vec<u8>,
    pub(super) filled: usize,
    /// When the first byte came.
    pub(super) since: Instant,
}

pub(super) struct Source {
    body: Body,
    /// Bytes of the body that are still wanted. `None` for all there are.
    left: Option<u64>,
    share: Share,
    /// How many bytes the limits allow now.
    granted: usize,
    /// When they allow so many more.
    turn: Option<(Instant, usize)>,
    patience: Duration,
    /// When the last byte came, or was allowed to.
    heard: Instant,
    secret: Option<Secret>,
}

struct Secret {
    decipher: Decipher,
    closed: Vec<u8>,
}

impl Source {
    pub(super) fn new(
        body: Body,
        left: Option<u64>,
        share: Share,
        patience: Duration,
        cipher: Option<&Cipher>,
    ) -> Result<Self> {
        let secret = cipher.map(|cipher| {
            Decipher::new(cipher).map(|decipher| Secret {
                decipher,
                closed: vec![0; 16 * 1024],
            })
        });
        Ok(Self {
            body,
            left,
            share,
            granted: 0,
            turn: None,
            patience,
            heard: Instant::now(),
            secret: secret.transpose()?,
        })
    }

    /// The page can take nothing more from here.
    pub(super) fn is_full(&self, page: &Page) -> bool {
        self.space(page) == 0
    }

    fn space(&self, page: &Page) -> usize {
        let margin = if self.secret.is_some() { MARGIN } else { 0 };
        (page.bytes.len() - page.filled).saturating_sub(margin)
    }

    /// Reads into the page until it is full or holds `most` more bytes, and ends once before that,
    /// when the first byte is in. True when this was all there is. When the future is dropped,
    /// what was read is in the page.
    pub(super) async fn fill(&mut self, page: &mut Page, most: u64) -> Result<bool> {
        let goal = usize::try_from(most)
            .unwrap_or(usize::MAX)
            .saturating_add(page.filled);
        loop {
            if self.left == Some(0) {
                return self.finish(page).map(|()| true);
            }
            let mut room = self.space(page).min(goal - page.filled);
            if room == 0 {
                return Ok(false);
            }
            if self.share.is_limited() {
                if self.granted == 0 {
                    self.wait().await;
                    continue;
                }
                room = room.min(self.granted);
            }
            let left = self.left.map_or(usize::MAX, |left| {
                usize::try_from(left).unwrap_or(usize::MAX)
            });
            let empty = page.filled == 0;
            let read = self.read(page, room.min(left)).await?;
            if read == 0 {
                if self.left.is_some() {
                    return Err(trouble(
                        TroubleKind::Cut,
                        "the server stopped before the end",
                    ));
                }
                return self.finish(page).map(|()| true);
            }
            self.heard = Instant::now();
            self.granted = self.granted.saturating_sub(read);
            self.left = self.left.map(|left| left - read as u64);
            // Deciphered they are fewer than were read, or none yet.
            if empty && page.filled > 0 {
                page.since = self.heard;
                return Ok(false);
            }
        }
    }

    /// Waits until the limits allow the next sip.
    async fn wait(&mut self) {
        let (begin, count) = match self.turn {
            Some(turn) => turn,
            None => *self.turn.insert(self.share.take()),
        };
        tokio::select! {
            () = sleep_until(begin) => {
                self.granted = count;
                self.heard = Instant::now();
            }
            () = self.share.changed() => {}
        }
        self.turn = None;
    }

    /// One read, and how many bytes it brought.
    async fn read(&mut self, page: &mut Page, most: usize) -> Result<usize> {
        let deadline = self.heard + self.patience;
        let free = page.bytes.get_mut(page.filled..).unwrap_or_default();
        let into = match &mut self.secret {
            Some(secret) => secret.closed.as_mut_slice(),
            None => &mut *free,
        };
        let most = most.min(into.len());
        let read = timeout_at(
            deadline,
            self.body.read(into.get_mut(..most).unwrap_or_default()),
        );
        let read = read
            .await
            .map_err(|_| trouble(TroubleKind::Silence, "no more bytes came"))??;
        page.filled += match &mut self.secret {
            Some(secret) => {
                let closed = secret.closed.get(..read).unwrap_or_default();
                secret.decipher.push(closed, free)
            }
            None => read,
        };
        Ok(read)
    }

    fn finish(&mut self, page: &mut Page) -> Result<()> {
        if let Some(secret) = &mut self.secret {
            let free = page.bytes.get_mut(page.filled..).unwrap_or_default();
            page.filled += secret.decipher.finish(free)?;
        }
        Ok(())
    }

    /// The body, for the case that it has a short rest.
    pub(super) fn into_body(self) -> Body {
        self.body
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::sync::mpsc::channel;

    use bloodlust_link::protocol::{Network, Proxy, ProxyMode, Request};
    use tokio::time::timeout;

    use super::super::limit::Groups;
    use super::*;
    use crate::http::{Http, Part};

    const SOON: Duration = Duration::from_secs(10);

    /// The lane writes a page when its first byte has waited long enough. So it has to hear of that
    /// byte when it comes, also when nothing follows and when the bytes are deciphered.
    #[tokio::test]
    async fn the_first_bytes_of_every_page_are_told_at_once() {
        for cipher in [
            None,
            Some(Cipher {
                key: "07".repeat(16),
                iv: "09".repeat(16),
            }),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/", listener.local_addr().unwrap());
            let (go, turns) = channel::<()>();
            let server = std::thread::spawn(move || {
                let (mut wire, _) = listener.accept().unwrap();
                let _ = wire.read(&mut [0; 4096]).unwrap();
                wire.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4800\r\n\r\n")
                    .unwrap();
                while turns.recv().is_ok() {
                    wire.write_all(&[5; 48]).unwrap();
                }
            });
            let http = Http::new(Network {
                user_agent: String::new(),
                proxy: Proxy {
                    mode: ProxyMode::None,
                    ..Proxy::default()
                },
                patience: 30,
                trust_all: false,
            });
            let request = Request {
                url,
                ..Request::default()
            };
            let body = http.ask(&request, Part::All).await.unwrap().body;
            let share = Groups::new().share(&[]);
            let mut source =
                Source::new(body, Some(4800), share, SOON * 2, cipher.as_ref()).unwrap();
            let mut page = Page {
                bytes: vec![0; 1024],
                filled: 0,
                since: Instant::now(),
            };
            for turn in 1..=3 {
                let begun = Instant::now();
                go.send(()).unwrap();
                let filled = timeout(SOON, source.fill(&mut page, 4800)).await;
                assert_eq!(filled, Ok(Ok(false)), "page {turn} with {cipher:?}");
                assert!(page.filled > 0);
                assert!(page.since >= begun, "page {turn} with {cipher:?}");
                page.filled = 0;
            }
            drop(go);
            server.join().unwrap();
        }
    }
}
