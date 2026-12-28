//! A web server for one file, on this computer only. It knows ranges, as most servers do, so the
//! file comes in several parts at once.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::ops::Range;

/// Large enough to be cut into parts.
pub(super) const SIZE: u64 = 12 << 20;

pub(super) struct Server {
    address: SocketAddr,
}

impl Server {
    /// It serves until the process ends.
    pub(super) fn start() -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                // Whoever hangs up has what was wanted.
                std::thread::spawn(move || serve(&stream));
            }
        });
        Ok(Self { address })
    }

    pub(super) fn url(&self) -> String {
        format!("http://{}/moonrise.bin", self.address)
    }
}

/// The bytes of the file in this range. No two parts of it are the same.
pub(super) fn part(range: Range<u64>) -> Vec<u8> {
    range
        .map(|at| (at.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 56).to_le_bytes()[0])
        .collect()
}

fn serve(stream: &TcpStream) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    loop {
        let mut head = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 {
                return Ok(());
            }
            if line.trim().is_empty() {
                break;
            }
            head.push(line.to_ascii_lowercase());
        }
        let wanted = head
            .iter()
            .find_map(|line| range(line.strip_prefix("range:")?));
        let range = wanted.clone().unwrap_or(0..SIZE);
        let status = if wanted.is_some() {
            "206 Partial Content"
        } else {
            "200 OK"
        };
        let mut answer = stream;
        write!(
            answer,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nETag: \"moon\"\r\n",
            range.end - range.start
        )?;
        if wanted.is_some() {
            write!(
                answer,
                "Content-Range: bytes {}-{}/{SIZE}\r\n",
                range.start,
                range.end - 1
            )?;
        }
        write!(answer, "\r\n")?;
        if !head.first().is_some_and(|line| line.starts_with("head ")) {
            answer.write_all(&part(range))?;
        }
    }
}

/// Reads `bytes=5-9` and `bytes=5-`. The end is the first byte that is not wanted.
fn range(text: &str) -> Option<Range<u64>> {
    let (from, to) = text.trim().strip_prefix("bytes=")?.split_once('-')?;
    let from = from.parse().ok().filter(|from| *from < SIZE)?;
    let to = if to.is_empty() {
        SIZE
    } else {
        to.parse::<u64>().ok()?.saturating_add(1).min(SIZE)
    };
    (from < to).then_some(from..to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_is_what_was_asked_for_and_never_past_the_end() {
        assert_eq!(range(" bytes=0-0\r\n"), Some(0..1));
        assert_eq!(range("bytes=5-9"), Some(5..10));
        assert_eq!(range("bytes=5-"), Some(5..SIZE));
        assert_eq!(range("bytes=5-99999999999"), Some(5..SIZE));
        for bad in [
            "bytes=9-5",
            "bytes=-5",
            "bytes=99999999999-",
            "lines=1-2",
            "bytes=x-y",
        ] {
            assert_eq!(range(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_part_of_the_file_is_the_same_from_wherever_it_is_asked() {
        let whole = part(0..1000);
        assert_eq!(part(300..500), whole[300..500]);
        assert_ne!(whole[..100], whole[100..200]);
    }
}
