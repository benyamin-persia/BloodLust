//! What is behind a link: the files in a zip.

use std::sync::mpsc::channel;
use std::time::Duration;

use bloodlust_host::Inside;
use bloodlust_link::protocol::Request;

use crate::rig::Rig;
use crate::server::{Server, Then};

const SOON: Duration = Duration::from_secs(20);

fn request(url: String) -> Request {
    Request {
        url,
        ..Request::default()
    }
}

/// So many bytes of files, and the list of one of them at the end.
fn zip(before: usize) -> Vec<u8> {
    let name = b"the castle/of otranto.txt";
    let mut list = b"PK\x01\x02".to_vec();
    list.resize(46, 0);
    list[24..28].copy_from_slice(&1234_u32.to_le_bytes());
    list[28] = u8::try_from(name.len()).unwrap();
    list.extend(name);
    let mut all = vec![7; before];
    all.extend(&list);
    all.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    all.extend(u32::try_from(list.len()).unwrap().to_le_bytes());
    all.extend(u32::try_from(before).unwrap().to_le_bytes());
    all.extend([0, 0]);
    all
}

fn inside(url: String) -> Option<Vec<Inside>> {
    let rig = Rig::new();
    let (tell, told) = channel();
    let host = rig.host.as_ref().unwrap();
    host.look_inside(request(url), move |found| tell.send(found).unwrap());
    told.recv_timeout(SOON).unwrap()
}

#[test]
fn a_zip_is_looked_into_without_loading_it() {
    let all = zip(3_000_000);
    let server = Server::start(move |asked, out| {
        let length = all.len() as u64;
        if asked.path == "/whole.zip" {
            out.head("200 OK", &format!("Content-Length: {length}"))?;
            out.raw(&all)?;
            return Ok(Then::Close);
        }
        let (from, until) = asked.range().unwrap_or((0, None));
        let until = until.unwrap_or(length).min(length);
        let head = format!(
            "Content-Length: {}\nContent-Range: bytes {from}-{}/{length}",
            until - from,
            until - 1
        );
        out.head("206 Partial Content", &head)?;
        let range = usize::try_from(from).unwrap()..usize::try_from(until).unwrap();
        out.raw(&all[range])?;
        Ok(Then::Keep)
    });
    let wanted = Inside {
        name: "the castle/of otranto.txt".to_owned(),
        size: 1234,
    };
    assert_eq!(inside(server.url("/a.zip")), Some(vec![wanted]));
    let asked = server.asked();
    let least = asked.iter().filter_map(|own| own.range()?.1).count();
    assert_eq!(least, asked.len(), "never more than a part");
    // One that only gives all of it is left alone.
    assert_eq!(inside(server.url("/whole.zip")), None);
}
