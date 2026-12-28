//! The core as a child process: messages in, events out, and what is left when it dies.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::protocol::{Event, Hello, Msg};

/// Longer than anything the core sends: a list of fifty thousand downloads is about 30 MB.
const MAX_LINE: usize = 128 * 1024 * 1024;
/// Messages that may wait for the core to read them. One that lets so many wait does not work any
/// more.
const MAX_WAITING: usize = 65_536;
/// What is kept of the core's stderr.
const MAX_LOG_LINES: usize = 20;
const MAX_LOG_LINE: usize = 400;
/// How long the core may take to write down what is not written yet.
const PATIENCE: Duration = Duration::from_secs(4);

/// What the reader hears from the core.
#[expect(
    clippy::large_enum_variant,
    reason = "moved once, and nearly always the large one"
)]
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    Event(Event),
    /// The core is gone and nobody asked it to leave. Nothing comes after this.
    Died(Death),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Death {
    /// "exit status: 1", in the words of the system.
    pub status: String,
    /// The last lines it wrote to stderr, oldest first.
    pub log: Vec<String>,
}

/// Speaks to the core from any thread. Whoever has something to report holds one.
#[derive(Clone, Debug)]
pub struct Voice {
    /// `None` ends the writer.
    messages: Sender<Option<Msg>>,
    waiting: Arc<AtomicUsize>,
    child: Arc<Mutex<Child>>,
}

impl Voice {
    /// Hands a message over and returns at once. No message is lost while the core lives: one that
    /// does not read is ended, and its death is told like any other.
    pub fn send(&self, message: Msg) {
        let waiting = self.waiting.fetch_add(1, Ordering::Relaxed);
        if self.messages.send(Some(message)).is_ok() && waiting >= MAX_WAITING {
            let _ = lock(&self.child).kill();
        }
    }
}

/// A running core. Dropping it asks the core to quit, waits a moment and then ends it. Until it is
/// gone, messages still go in and events still come out: it may have files to close.
#[derive(Debug)]
pub struct Core {
    voice: Voice,
    child: Arc<Mutex<Child>>,
    /// Set when the core was asked to go: its end is no death then.
    leaving: Arc<AtomicBool>,
    /// Closes when the core has ended and has been waited for.
    ended: Receiver<()>,
}

impl Core {
    /// Starts the program at `path` and says hello. `sink` runs on a reader thread, for every
    /// event in order, and once with [`Output::Died`] when the core ends without being asked.
    pub fn start(
        path: &Path,
        hello: Hello,
        sink: impl FnMut(Output) + Send + 'static,
    ) -> io::Result<Self> {
        let mut command = Command::new(path);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        no_console(&mut command);
        let child = Arc::new(Mutex::new(command.spawn()?));
        let leaving = Arc::new(AtomicBool::new(false));
        let (messages, inbox) = mpsc::channel();
        let (end, ended) = mpsc::channel();
        let voice = Voice {
            messages,
            waiting: Arc::new(AtomicUsize::new(0)),
            child: Arc::clone(&child),
        };
        voice.send(Msg::Hello(hello));

        let reader = Reader {
            child: Arc::clone(&child),
            leaving: Arc::clone(&leaving),
            voice: voice.clone(),
            sink,
        };
        let started = reader.start(inbox, end);
        if started.is_err() {
            let mut child = lock(&child);
            let _ = child.kill();
            let _ = child.wait();
        }
        started.map(|()| Self {
            voice,
            child,
            leaving,
            ended,
        })
    }

    /// See [`Voice::send`].
    pub fn send(&self, message: Msg) {
        self.voice.send(message);
    }

    pub fn voice(&self) -> Voice {
        self.voice.clone()
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.leaving.store(true, Ordering::SeqCst);
        self.send(Msg::Quit);
        // The sender lives in the reader thread and is dropped there, so any answer is the end.
        if self.ended.recv_timeout(PATIENCE) == Err(mpsc::RecvTimeoutError::Timeout) {
            let _ = lock(&self.child).kill();
            let _ = self.ended.recv_timeout(PATIENCE);
        }
    }
}

struct Reader<F> {
    child: Arc<Mutex<Child>>,
    leaving: Arc<AtomicBool>,
    voice: Voice,
    sink: F,
}

impl<F: FnMut(Output) + Send + 'static> Reader<F> {
    /// One thread for each pipe. `end` is dropped when the core has ended.
    fn start(self, inbox: Receiver<Option<Msg>>, end: Sender<()>) -> io::Result<()> {
        let missing = || io::Error::other("the core has no pipes");
        let mut child = lock(&self.child);
        let stdin = child.stdin.take().ok_or_else(missing)?;
        let stdout = child.stdout.take().ok_or_else(missing)?;
        let stderr = child.stderr.take().ok_or_else(missing)?;
        drop(child);
        let waiting = Arc::clone(&self.voice.waiting);
        spawn("core-in", move || write_messages(stdin, &inbox, &waiting))?;
        let log = spawn("core-log", move || last_lines(BufReader::new(stderr)))?;
        let reading = spawn("core-out", move || {
            self.run(BufReader::with_capacity(64 * 1024, stdout), log);
            drop(end);
        });
        reading.map(drop)
    }

    fn run(mut self, stdout: impl BufRead, log: thread::JoinHandle<Vec<String>>) {
        read_events(stdout, |event| (self.sink)(Output::Event(event)));
        // Output is closed: the core has ended, or is of no use any more.
        let status = self.reap();
        let _ = self.voice.messages.send(None);
        if !self.leaving.load(Ordering::SeqCst) {
            // A grandchild may hold stderr open, so the log is not waited for long.
            let read = wait_for(25, || log.is_finished().then_some(()));
            let log = read.and_then(|()| log.join().ok()).unwrap_or_default();
            (self.sink)(Output::Died(Death { status, log }));
        }
    }

    fn reap(&self) -> String {
        let ended = wait_for(50, || lock(&self.child).try_wait().transpose());
        let ended = ended.unwrap_or_else(|| {
            let mut child = lock(&self.child);
            let _ = child.kill();
            child.wait()
        });
        ended.map_or_else(|error| error.to_string(), |status| status.to_string())
    }
}

/// Looks fifty times a second until there is something, that many times at most.
fn wait_for<T>(looks: u32, mut look: impl FnMut() -> Option<T>) -> Option<T> {
    for _ in 0..looks {
        if let Some(found) = look() {
            return Some(found);
        }
        thread::sleep(Duration::from_millis(20));
    }
    None
}

fn lock(child: &Mutex<Child>) -> MutexGuard<'_, Child> {
    child.lock().unwrap_or_else(PoisonError::into_inner)
}

fn write_messages(mut stdin: ChildStdin, inbox: &Receiver<Option<Msg>>, waiting: &AtomicUsize) {
    let mut line = Vec::new();
    while let Ok(Some(message)) = inbox.recv() {
        waiting.fetch_sub(1, Ordering::Relaxed);
        line.clear();
        if serde_json::to_writer(&mut line, &message).is_err() {
            continue;
        }
        line.push(b'\n');
        if stdin.write_all(&line).is_err() {
            return;
        }
    }
}

/// Calls `each` for every line that is an event. A line that is not one, or is too long, is
/// skipped and never becomes another event.
fn read_events(mut input: impl BufRead, mut each: impl FnMut(Event)) {
    let mut line = Vec::new();
    loop {
        match read_line(&mut input, &mut line, MAX_LINE) {
            Ok(Line::Whole) => match serde_json::from_slice(&line) {
                Ok(event) => each(event),
                Err(error) => eprintln!("bloodlust: skipped a line from the core: {error}"),
            },
            Ok(Line::Long) => eprintln!("bloodlust: skipped a line from the core: too long"),
            Ok(Line::End) | Err(_) => return,
        }
        // One long section must not keep its memory for good.
        line.shrink_to(256 * 1024);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Line {
    Whole,
    /// Cut at the limit; the rest was read and thrown away.
    Long,
    End,
}

/// The next line without its newline. Text after the last newline is a line that broke off.
fn read_line(input: &mut impl BufRead, line: &mut Vec<u8>, limit: usize) -> io::Result<Line> {
    line.clear();
    let mut long = false;
    loop {
        let chunk = match input.fill_buf() {
            Ok(chunk) => chunk,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if chunk.is_empty() {
            return Ok(Line::End);
        }
        let end = chunk.iter().position(|byte| *byte == b'\n');
        let part = end.and_then(|end| chunk.get(..end)).unwrap_or(chunk);
        let room = limit.saturating_sub(line.len());
        long |= part.len() > room;
        line.extend_from_slice(part.get(..room).unwrap_or(part));
        let used = end.map_or(chunk.len(), |end| end + 1);
        input.consume(used);
        if end.is_some() {
            return Ok(if long { Line::Long } else { Line::Whole });
        }
    }
}

/// Reads to the end and keeps the last lines.
fn last_lines(mut input: impl BufRead) -> Vec<String> {
    let mut kept = VecDeque::with_capacity(MAX_LOG_LINES);
    let mut line = Vec::new();
    while let Ok(got) = read_line(&mut input, &mut line, MAX_LOG_LINE) {
        let text = String::from_utf8_lossy(&line).trim().to_owned();
        if !text.is_empty() {
            if kept.len() == MAX_LOG_LINES {
                kept.pop_front();
            }
            kept.push_back(text);
        }
        if got == Line::End {
            break;
        }
    }
    kept.into()
}

fn spawn<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> io::Result<thread::JoinHandle<T>> {
    thread::Builder::new()
        .name(name.to_owned())
        .stack_size(512 * 1024)
        .spawn(work)
}

#[cfg(windows)]
fn no_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn no_console(_: &mut Command) {}

/// `bloodlust-core`, with the ending programs have here.
pub fn core_name() -> String {
    format!("bloodlust-core{}", std::env::consts::EXE_SUFFIX)
}

/// The core that belongs to the program at `exe`: beside it, once links are followed, because
/// `/usr/bin/bloodlust` is a link into `/usr/lib/bloodlust`. Never looked for in `PATH`.
pub fn find_core(exe: &Path) -> Option<PathBuf> {
    let real = exe.canonicalize().unwrap_or_else(|_| exe.to_owned());
    let core = real.with_file_name(core_name());
    core.is_file().then_some(core)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    fn events(input: &[u8]) -> Vec<Event> {
        let mut got = Vec::new();
        read_events(Cursor::new(input), |event| got.push(event));
        got
    }

    fn ready(version: &str) -> Event {
        Event::Ready {
            version: version.into(),
        }
    }

    #[test]
    fn damaged_lines_are_skipped_and_the_next_one_counts() {
        let input = b"{\"ready\":{\"version\":\"1\"}}\n\nnonsense\n{\"ready\":{}}\n{\"later\":1}\n\xff\xfe\n{\"ready\":{\"version\":\"2\"}}\r\n{\"ready\":{\"version\":\"cut";
        assert_eq!(events(input), [ready("1"), ready("2")]);
    }

    /// A signal breaks off every other read.
    struct Interrupted<R>(R, bool);

    impl<R: Read> Read for Interrupted<R> {
        fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
            self.1 = !self.1;
            if self.1 {
                Err(io::ErrorKind::Interrupted.into())
            } else {
                self.0.read(to)
            }
        }
    }

    /// However the lines arrive, in whatever parts, the same comes out.
    #[test]
    fn lines_do_not_depend_on_how_they_arrive() {
        let mut seed = 0x9e37_79b9_u64;
        let mut pick = |below: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            usize::try_from(seed % u64::from(below)).unwrap()
        };
        for _ in 0..2000 {
            let text: Vec<u8> = (0..pick(60)).map(|_| b"\nab"[pick(3)]).collect();
            let limit = 1 + pick(8);
            let input = Interrupted(Cursor::new(&text), false);
            let mut input = BufReader::with_capacity(1 + pick(9), input);
            let mut line = Vec::new();
            let mut lines: Vec<_> = text.split(|byte| *byte == b'\n').collect();
            // What no newline ends is a line that broke off.
            lines.pop();
            for whole in lines {
                let got = read_line(&mut input, &mut line, limit).unwrap();
                let cut = whole.len() > limit;
                assert_eq!(got, if cut { Line::Long } else { Line::Whole });
                assert_eq!(line, &whole[..whole.len().min(limit)]);
            }
            assert_eq!(read_line(&mut input, &mut line, limit).unwrap(), Line::End);
        }
    }

    #[test]
    fn a_long_list_fits() {
        let long = "x".repeat(4_000_000);
        let input = format!("{{\"ready\":{{\"version\":\"{long}\"}}}}\n");
        assert_eq!(events(input.as_bytes()), [ready(&long)]);
    }

    #[test]
    fn the_log_keeps_the_last_lines_and_cuts_long_ones() {
        use std::fmt::Write;
        let mut text = String::new();
        for n in 0..100 {
            writeln!(text, "line {n}").unwrap();
        }
        text.push_str(&"x".repeat(10_000));
        text.push('\n');
        text.push_str("last words");
        let log = last_lines(Cursor::new(text));
        assert_eq!(log.len(), MAX_LOG_LINES);
        assert_eq!(log[0], "line 82");
        assert_eq!(log[18], "x".repeat(MAX_LOG_LINE));
        assert_eq!(log[19], "last words");
    }

    #[cfg(unix)]
    #[test]
    fn the_core_is_found_through_a_link() {
        let dir = std::env::temp_dir().join(format!("bloodlust-find-{}", std::process::id()));
        let lib = dir.join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("bloodlust"), "").unwrap();
        std::os::unix::fs::symlink(lib.join("bloodlust"), dir.join("bloodlust")).unwrap();
        assert_eq!(find_core(&dir.join("bloodlust")), None);
        std::fs::write(lib.join("bloodlust-core"), "").unwrap();
        let found = find_core(&dir.join("bloodlust"));
        assert_eq!(
            found,
            Some(lib.canonicalize().unwrap().join("bloodlust-core"))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
