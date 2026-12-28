//! A web server for tests. It reads questions, and a script answers them, well or badly.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use rustls::{ServerConfig, ServerConnection, StreamOwned};
use socket2::SockRef;

use crate::content;

/// One question, as it came.
#[derive(Clone, Debug, Default)]
pub(crate) struct Asked {
    pub(crate) line: String,
    pub(crate) path: String,
    pub(crate) headers: Vec<(String, String)>,
    /// Which connection it came over, counted from 0.
    pub(crate) connection: usize,
    /// Which question it is, counted from 0.
    pub(crate) count: usize,
}

impl Asked {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        let found = self
            .headers
            .iter()
            .find(|(other, _)| other.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }

    /// `bytes=3-9` is 3 to 10.
    pub(crate) fn range(&self) -> Option<(u64, Option<u64>)> {
        let (from, last) = self
            .header("range")?
            .strip_prefix("bytes=")?
            .split_once('-')?;
        let until = last.parse::<u64>().ok().map(|last| last + 1);
        Some((from.parse().ok()?, until))
    }
}

/// What becomes of the connection after an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Then {
    Keep,
    Close,
    /// As when a cable is pulled and put back: the other side hears that nobody knows it.
    Reset,
}

pub(crate) trait Pipe: Read + Write + Send {
    fn socket(&self) -> &TcpStream;
}

impl Pipe for TcpStream {
    fn socket(&self) -> &TcpStream {
        self
    }
}

impl Pipe for StreamOwned<ServerConnection, TcpStream> {
    fn socket(&self) -> &TcpStream {
        self.get_ref()
    }
}

/// The way back to who asked.
pub(crate) struct Out<'a> {
    pub(crate) pipe: &'a mut dyn Pipe,
    stopped: &'a AtomicBool,
}

impl Out<'_> {
    pub(crate) fn raw(&mut self, bytes: impl AsRef<[u8]>) -> io::Result<()> {
        self.pipe.write_all(bytes.as_ref())?;
        self.pipe.flush()
    }

    /// Status, headers with `\n` between them, and the empty line.
    pub(crate) fn head(&mut self, status: &str, headers: &str) -> io::Result<()> {
        let mut head = format!("HTTP/1.1 {status}\r\n");
        for line in headers
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
        {
            head += line;
            head += "\r\n";
        }
        self.raw(head + "\r\n")
    }

    /// Bytes of the file, as fast as they go.
    pub(crate) fn bytes(&mut self, seed: u64, range: Range<u64>) -> io::Result<()> {
        let mut at = range.start;
        while at < range.end {
            let until = range.end.min(at + 64 * 1024);
            self.pipe.write_all(&content(seed, at, until))?;
            at = until;
        }
        self.pipe.flush()
    }

    /// The answer of a good server that has this file: a part where one was asked for.
    pub(crate) fn file(&mut self, asked: &Asked, seed: u64, size: u64) -> io::Result<Then> {
        self.file_with(asked, seed, size, "ETag: \"one\"")
    }

    pub(crate) fn file_with(
        &mut self,
        asked: &Asked,
        seed: u64,
        size: u64,
        headers: &str,
    ) -> io::Result<Then> {
        let range = self.file_head(asked, size, headers)?;
        self.bytes(seed, range)?;
        Ok(Then::Keep)
    }

    /// Only the head of that, and which bytes have to follow.
    pub(crate) fn file_head(
        &mut self,
        asked: &Asked,
        size: u64,
        headers: &str,
    ) -> io::Result<Range<u64>> {
        let Some((from, until)) = asked.range() else {
            self.head(
                "200 OK",
                &format!("Content-Length: {size}\nAccept-Ranges: bytes\n{headers}"),
            )?;
            return Ok(0..size);
        };
        let until = until.unwrap_or(size).min(size);
        if from >= size {
            self.head(
                "416 No",
                &format!("Content-Length: 0\nContent-Range: bytes */{size}"),
            )?;
            return Ok(0..0);
        }
        let (length, last) = (until - from, until - 1);
        self.head(
            "206 Partial Content",
            &format!(
                "Content-Length: {length}\nContent-Range: bytes {from}-{last}/{size}\n{headers}"
            ),
        )?;
        Ok(from..until)
    }

    /// Says nothing until the other side hangs up, or the test is over.
    pub(crate) fn stall(&mut self) -> io::Result<Then> {
        let socket = self.pipe.socket().try_clone()?;
        socket.set_read_timeout(Some(Duration::from_millis(20)))?;
        while !self.stopped.load(Ordering::Relaxed) {
            match (&socket).read(&mut [0; 64]) {
                Ok(0) => break,
                Err(error)
                    if !matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                _ => {}
            }
        }
        Ok(Then::Close)
    }
}

type Script = dyn Fn(&Asked, &mut Out<'_>) -> io::Result<Then> + Send + Sync;

pub(crate) struct Server {
    address: SocketAddr,
    https: bool,
    state: Arc<State>,
}

struct State {
    script: Box<Script>,
    tls: Option<Arc<ServerConfig>>,
    connections: AtomicUsize,
    asked: Mutex<Vec<Asked>>,
    stopped: AtomicBool,
}

impl Server {
    pub(crate) fn start(
        script: impl Fn(&Asked, &mut Out<'_>) -> io::Result<Then> + Send + Sync + 'static,
    ) -> Self {
        Self::with(None, script)
    }

    pub(crate) fn with(
        tls: Option<Arc<ServerConfig>>,
        script: impl Fn(&Asked, &mut Out<'_>) -> io::Result<Then> + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let https = tls.is_some();
        let state = Arc::new(State {
            script: Box::new(script),
            tls,
            connections: AtomicUsize::new(0),
            asked: Mutex::default(),
            stopped: AtomicBool::new(false),
        });
        let shared = Arc::clone(&state);
        thread::spawn(move || {
            for stream in listener.incoming() {
                if shared.stopped.load(Ordering::Relaxed) {
                    return;
                }
                let (stream, shared) = (stream.unwrap(), Arc::clone(&shared));
                // The other side may leave at any time, and that is what many tests are about.
                thread::spawn(move || drop(shared.attend(stream)));
            }
        });
        Self {
            address,
            https,
            state,
        }
    }

    /// A good server with one file.
    pub(crate) fn good(seed: u64, size: u64) -> Self {
        Self::start(move |asked, out| out.file(asked, seed, size))
    }

    pub(crate) fn port(&self) -> u16 {
        self.address.port()
    }

    pub(crate) fn url(&self, path: &str) -> String {
        let scheme = if self.https { "https" } else { "http" };
        format!("{scheme}://localhost:{}{path}", self.address.port())
    }

    /// Everything that was asked so far.
    pub(crate) fn asked(&self) -> Vec<Asked> {
        self.state.asked.lock().unwrap().clone()
    }

    pub(crate) fn connections(&self) -> usize {
        self.state.connections.load(Ordering::Relaxed)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.state.stopped.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect(self.address);
    }
}

impl State {
    fn attend(&self, stream: TcpStream) -> io::Result<()> {
        let connection = self.connections.fetch_add(1, Ordering::Relaxed);
        stream.set_nodelay(true)?;
        let socket = stream.try_clone()?;
        let mut pipe: Box<dyn Pipe> = match &self.tls {
            Some(tls) => {
                let session = ServerConnection::new(Arc::clone(tls)).map_err(io::Error::other)?;
                Box::new(StreamOwned::new(session, stream))
            }
            None => Box::new(stream),
        };
        loop {
            let Some(mut asked) = read(&mut pipe)? else {
                return Ok(());
            };
            asked.connection = connection;
            {
                let mut all = self.asked.lock().unwrap();
                asked.count = all.len();
                all.push(asked.clone());
            }
            let mut out = Out {
                pipe: &mut *pipe,
                stopped: &self.stopped,
            };
            match (self.script)(&asked, &mut out)? {
                Then::Keep => {}
                Then::Close => return socket.shutdown(Shutdown::Both),
                Then::Reset => return SockRef::from(&socket).set_linger(Some(Duration::ZERO)),
            }
        }
    }
}

fn read(pipe: &mut Box<dyn Pipe>) -> io::Result<Option<Asked>> {
    // One byte at a time, so that nothing of the next question is lost.
    let mut reader = BufReader::with_capacity(1, pipe);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end().to_owned();
        if line.is_empty() {
            break;
        }
        lines.push(line);
    }
    let line = lines.remove(0);
    Ok(Some(Asked {
        path: line.split(' ').nth(1).unwrap_or_default().to_owned(),
        line,
        headers: lines
            .iter()
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        ..Asked::default()
    }))
}
