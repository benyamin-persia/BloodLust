//! Knocks at the door of the BloodLust that runs: for the command line, and for a second start.

use std::fs;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::Path;
use std::time::Duration;

use bloodlust_link::protocol::{Download, Id, Offer};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::serve::{Hello, Offered, Which};
use super::{FILE, Sign};

/// It is on this computer, and it only has to pass things on.
const PATIENCE: Duration = Duration::from_secs(10);

/// A BloodLust that runs. Every call waits for its answer.
#[derive(Debug)]
pub struct Client {
    sign: Sign,
}

impl Client {
    /// The one that uses this folder, if it runs and answers.
    pub fn find(data_dir: &Path) -> Option<Self> {
        let sign = fs::read(data_dir.join(FILE)).ok()?;
        let client = Self {
            sign: serde_json::from_slice(&sign).ok()?,
        };
        let hello: Hello = serde_json::from_slice(&client.ask("GET", "/", &[]).ok()?).ok()?;
        (hello.name == "BloodLust").then_some(client)
    }

    /// `queue` is the name of the queue it is for.
    pub fn offer(&self, offer: &Offer, queue: Option<&str>) -> io::Result<()> {
        let offered = Offered {
            offer: offer.clone(),
            queue: queue.map(str::to_owned),
        };
        self.post("/offer", &offered)
    }

    pub fn downloads(&self) -> io::Result<Vec<Download>> {
        self.get("/downloads")
    }

    /// The names of the queues.
    pub fn queues(&self) -> io::Result<Vec<String>> {
        self.get("/queues")
    }

    /// Without any it pauses all of them.
    pub fn pause(&self, ids: &[Id]) -> io::Result<()> {
        self.post("/pause", &Which { ids: ids.to_vec() })
    }

    /// Without any it resumes all of them.
    pub fn resume(&self, ids: &[Id]) -> io::Result<()> {
        self.post("/resume", &Which { ids: ids.to_vec() })
    }

    /// Brings the window to the front.
    pub fn show(&self) -> io::Result<()> {
        self.ask("POST", "/show", &[]).map(drop)
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> io::Result<T> {
        Ok(serde_json::from_slice(&self.ask("GET", path, &[])?)?)
    }

    fn post(&self, path: &str, body: &impl Serialize) -> io::Result<()> {
        self.ask("POST", path, &serde_json::to_vec(body)?).map(drop)
    }

    fn ask(&self, method: &str, path: &str, body: &[u8]) -> io::Result<Vec<u8>> {
        let Sign { port, key } = &self.sign;
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, *port))?;
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        let head = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {key}\r\n\
             Content-Length: {}\r\n\r\n",
            body.len()
        );
        stream.write_all(&[head.as_bytes(), body].concat())?;
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer)?;
        read(&answer)
    }
}

/// The body of a good answer.
fn read(answer: &[u8]) -> io::Result<Vec<u8>> {
    let mut fields = [httparse::EMPTY_HEADER; 16];
    let mut head = httparse::Response::new(&mut fields);
    let parsed = head.parse(answer).map_err(io::Error::other)?;
    match (parsed, head.code) {
        (httparse::Status::Complete(length), Some(200 | 204)) => {
            Ok(answer.get(length..).unwrap_or_default().to_vec())
        }
        (_, status) => {
            let status = status.unwrap_or_default();
            Err(io::Error::other(format!(
                "BloodLust answered with HTTP {status}"
            )))
        }
    }
}
