//! What a server says before the bytes.

use std::time::SystemTime;

use bloodlust_link::protocol::{Answer, TroubleKind};
use rune_deflate::Format;

use super::address::Address;
use super::body::{Chunk, Framing};
use crate::trouble::{Result, trouble};

/// How the bytes of the body differ from those of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Packing {
    None,
    Known(Format),
    /// We asked for none, and cannot undo this one.
    Other(String),
}

/// The part of the file that came, from its first byte to the byte after its last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) from: u64,
    pub(crate) until: u64,
}

pub(crate) struct Head {
    pub(crate) answer: Answer,
    /// Only of a 206.
    pub(crate) span: Option<Span>,
    pub(crate) framing: Framing,
    pub(crate) packing: Packing,
    /// The connection carries another request after the body.
    pub(crate) keeps: bool,
    pub(crate) location: String,
}

impl Head {
    /// Reads the head at the start of `bytes`, and says how long it was. `None` when more is
    /// needed.
    pub(crate) fn parse(bytes: &[u8], from: &Address) -> Result<Option<(Self, usize)>> {
        let mut fields = [httparse::EMPTY_HEADER; 128];
        let mut read = httparse::Response::new(&mut fields);
        let status = httparse::ParserConfig::default()
            .allow_spaces_after_header_name_in_responses(true)
            .allow_obsolete_multiline_headers_in_responses(true)
            .ignore_invalid_headers_in_responses(true)
            .parse_response(&mut read, bytes)
            .map_err(|error| trouble(TroubleKind::Cut, format!("no answer in HTTP: {error}")))?;
        let httparse::Status::Complete(length) = status else {
            return Ok(None);
        };
        let find = |name: &str| {
            let mut found = read
                .headers
                .iter()
                .filter(|field| field.name.eq_ignore_ascii_case(name));
            found.next().map_or_default(|field| text(field.value))
        };
        let status = read.code.unwrap_or_default();
        let media = find("content-type");
        let packing = packing(&find("content-encoding"), &media, from);
        let length_field = find("content-length");
        let body = length_field
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .parse()
            .ok();
        let (span, total) = range(&find("content-range"));
        let plain = packing == Packing::None;
        let partial = status == 206 && plain && span.is_some();
        let framing = if matches!(status, 204 | 304) {
            Framing::Length(0)
        } else if find("transfer-encoding")
            .to_ascii_lowercase()
            .contains("chunked")
        {
            Framing::Chunked(Chunk::Size)
        } else {
            body.map_or(Framing::Close, Framing::Length)
        };
        let size = match status {
            206 | 416 => total,
            _ if framing == Framing::Close || matches!(framing, Framing::Chunked(_)) => None,
            _ => body,
        };
        let connection = find("connection").to_ascii_lowercase();
        let head = Self {
            answer: Answer {
                status,
                url: from.as_str().to_owned(),
                size: size.filter(|_| plain),
                ranges: partial,
                etag: find("etag"),
                modified: find("last-modified"),
                media,
                disposition: find("content-disposition"),
                retry_after: retry_after(&find("retry-after"), SystemTime::now()),
            },
            span: span.filter(|_| partial),
            framing,
            packing,
            keeps: if read.version == Some(0) {
                connection.contains("keep-alive")
            } else {
                !connection.contains("close")
            },
            location: find("location"),
        };
        Ok(Some((head, length)))
    }
}

/// Bytes that are no UTF-8 are Latin-1, which has the first 256 letters of Unicode.
fn text(bytes: &[u8]) -> String {
    str::from_utf8(bytes)
        .map_or_else(
            |_| bytes.iter().copied().map(char::from).collect(),
            str::to_owned,
        )
        .trim()
        .to_owned()
}

/// `bytes 0-499/1234`, where either half may be a star.
fn range(field: &str) -> (Option<Span>, Option<u64>) {
    let field = field.trim_start_matches(|letter: char| !letter.is_ascii_digit() && letter != '*');
    let Some((span, total)) = field.split_once('/') else {
        return (None, None);
    };
    let total: Option<u64> = total.trim().parse().ok();
    let span = span.split_once('-').and_then(|(from, last)| {
        let from = from.trim().parse().ok()?;
        let until = last.trim().parse::<u64>().ok()?.checked_add(1)?;
        let fits = from < until && total.is_none_or(|total| until <= total);
        fits.then_some(Span { from, until })
    });
    (span, total)
}

/// Some servers say that an archive is packed, and mean that it is an archive. Unpacking that one
/// would give another file than the one that was wanted.
fn packing(field: &str, media: &str, from: &Address) -> Packing {
    let field = field.trim().to_ascii_lowercase();
    let format = match field.as_str() {
        "" | "identity" | "none" | "utf-8" | "binary" => return Packing::None,
        "gzip" | "x-gzip" => Format::Gzip,
        "deflate" => Format::Zlib,
        _ => return Packing::Other(field),
    };
    let media = media.to_ascii_lowercase();
    let path = from.target();
    let path = path
        .split('?')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let archive = media.contains("gzip")
        || media.contains("compressed")
        || media.contains("x-tar")
        || [".gz", ".tgz", ".svgz"]
            .iter()
            .any(|ending| path.ends_with(ending));
    if archive {
        Packing::None
    } else {
        Packing::Known(format)
    }
}

/// Seconds, or a date.
fn retry_after(field: &str, now: SystemTime) -> u64 {
    field.parse().unwrap_or_else(|_| {
        let date = httpdate::parse_http_date(field).ok();
        let left = date.and_then(|date| date.duration_since(now).ok());
        left.map_or(0, |left| left.as_secs())
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn read(url: &str, head: &str) -> Head {
        let from = Address::parse(url).unwrap();
        let head = head.replace('\n', "\r\n") + "\r\n\r\n";
        Head::parse(head.as_bytes(), &from).unwrap().unwrap().0
    }

    #[test]
    fn a_part_says_where_it_belongs() {
        let head = read(
            "http://a.org/b",
            "HTTP/1.1 206 Partial\ncontent-range: bytes 5-9/20\nContent-Length: 5\nETag: \"x\"",
        );
        assert_eq!(head.span, Some(Span { from: 5, until: 10 }));
        assert_eq!((head.answer.size, head.answer.ranges), (Some(20), true));
        assert_eq!((head.framing, head.keeps), (Framing::Length(5), true));
        assert_eq!(head.answer.etag, "\"x\"");
        for odd in [
            "bytes 9-5/20",
            "bytes 5-20/20",
            "bytes */20",
            "5-9",
            "",
            "bytes 1-18446744073709551615/*",
        ] {
            assert_eq!(range(odd).0, None, "{odd}");
        }
        assert_eq!(
            range("bytes 0-0/*"),
            (Some(Span { from: 0, until: 1 }), None)
        );
        assert_eq!(range("bytes */20"), (None, Some(20)));
    }

    #[test]
    fn an_answer_that_is_packed_has_no_size_and_no_parts() {
        let packed = "HTTP/1.1 200 OK\nContent-Encoding: gzip\nContent-Length: 5";
        let head = read("http://a.org/b.json", packed);
        assert_eq!(
            (head.answer.size, head.packing),
            (None, Packing::Known(Format::Gzip))
        );
        let head = read("http://a.org/b.tar.gz?c", packed);
        assert_eq!((head.answer.size, head.packing), (Some(5), Packing::None));
        let head = read("http://a.org/b", &packed.replace("gzip", "br"));
        assert_eq!(head.packing, Packing::Other("br".into()));
        let part = "HTTP/1.1 206 P\nContent-Encoding: gzip\nContent-Range: bytes 0-4/9";
        let head = read("http://a.org/b", part);
        assert_eq!((head.span, head.answer.ranges), (None, false));
    }

    #[test]
    fn letters_of_old_servers_are_not_lost() {
        let from = Address::parse("http://a.org").unwrap();
        let head =
            b"HTTP/1.0 200 OK\r\nContent-Disposition: attachment; filename=\"\xfcber.zip\"\r\n\r\n";
        let (head, length) = Head::parse(head, &from).unwrap().unwrap();
        assert_eq!(head.answer.disposition, "attachment; filename=\"über.zip\"");
        assert_eq!(
            (head.framing, head.keeps, length),
            (Framing::Close, false, 73)
        );
        assert!(
            Head::parse(b"HTTP/1.1 200 OK\r\nA: b", &from)
                .unwrap()
                .is_none()
        );
        assert!(Head::parse(b"SSH-2.0-OpenSSH_9\r\n\r\n", &from).is_err());
    }

    #[test]
    fn a_server_names_the_time_to_come_back() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert_eq!(retry_after("120", now), 120);
        assert_eq!(retry_after("Mon, 12 Jan 1970 13:47:10 GMT", now), 30);
        assert_eq!(retry_after("Mon, 12 Jan 1970 13:46:00 GMT", now), 0);
        assert_eq!(retry_after("soon", now), 0);
    }
}
