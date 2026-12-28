//! The veins against servers of every kind.

use std::fs;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use bloodlust_link::protocol::{Allocate, End, Header, TroubleKind, VeinOrder, VeinReport};

use crate::rig::{Rig, Wish};
use crate::server::{Asked, Out, Server, Then};

const MB: u64 = 1024 * 1024;

fn trimmed(rig: &mut Rig, lane: u64) -> u64 {
    rig.wait(|report| match report {
        VeinReport::Trimmed {
            lane: cut, until, ..
        } if *cut == lane => Some(*until),
        _ => None,
    })
}

#[test]
fn lanes_fill_a_file_together() {
    let size = 40 * MB + 123;
    let server = Server::good(1, size);
    let mut rig = Rig::new();
    rig.open(1, Some(size));
    let step = size / 8;
    for lane in 0..8 {
        let until = if lane == 7 {
            None
        } else {
            Some((lane + 1) * step)
        };
        let wish = Wish {
            from: lane * step,
            until,
            size: Some(size),
            ..Wish::new(server.url("/a"))
        };
        rig.draw(1, lane, wish);
    }
    let opened = rig.wait(|report| match report {
        VeinReport::Opened { length, .. } => Some(*length),
        _ => None,
    });
    assert_eq!(opened, 0);
    let mut left: Vec<u64> = (0..8).collect();
    while !left.is_empty() {
        let (lane, at, end) = rig.wait(|report| match report {
            VeinReport::Ended { lane, at, end, .. } => Some((*lane, *at, end.clone())),
            _ => None,
        });
        assert_eq!(
            (at, end),
            (if lane == 7 { size } else { (lane + 1) * step }, End::Full)
        );
        left.retain(|other| *other != lane);
    }
    rig.close(1);
    rig.holds(1, 1, 0, size);
    assert_eq!(fs::metadata(rig.path(1)).unwrap().len(), size);
    let answers = rig.seen.iter().filter_map(|report| match report {
        VeinReport::Began { answer, .. } => Some(answer),
        _ => None,
    });
    for answer in answers {
        assert_eq!(
            (answer.status, answer.size, answer.ranges),
            (206, Some(size), true)
        );
    }
}

#[test]
fn a_server_without_parts_or_size_is_read_to_its_end() {
    let chunked = |_: &Asked, out: &mut Out<'_>| {
        out.head("200 OK", "Transfer-Encoding: chunked")?;
        for (from, until) in [(0, 1), (1, 70_000), (70_000, 300_001)] {
            out.raw(format!("{:x};x=1\r\n", until - from))?;
            out.bytes(2, from..until)?;
            out.raw("\r\n")?;
        }
        out.raw("0\r\nA: b\r\n\r\n")?;
        Ok(Then::Keep)
    };
    let closing = |_: &Asked, out: &mut Out<'_>| {
        out.head("200 OK", "")?;
        out.bytes(2, 0..300_001)?;
        Ok(Then::Close)
    };
    for server in [Server::start(chunked), Server::start(closing)] {
        let mut rig = Rig::new();
        rig.open(1, None);
        rig.draw(
            1,
            1,
            Wish {
                whole: true,
                ..Wish::new(server.url("/a"))
            },
        );
        assert_eq!(rig.end(1), (300_001, End::Full));
        rig.close(1);
        rig.holds(1, 2, 0, 300_001);
        assert_eq!(server.asked()[0].range(), None);
    }
}

#[test]
fn an_answer_that_is_not_what_was_asked_for_writes_nothing() {
    type Script = fn(&Asked, &mut Out<'_>) -> io::Result<Then>;
    let part = |headers: &'static str, count: u64| {
        move |_: &Asked, out: &mut Out<'_>| {
            out.head(
                "206 Partial Content",
                &format!("Content-Length: {count}\n{headers}"),
            )?;
            out.bytes(9, 0..count)?;
            Ok(Then::Keep)
        }
    };
    let start = |script: Script| Server::start(script);
    let cases: Vec<(&str, Server, TroubleKind)> = vec![
        (
            "all of it",
            start(|_, out| {
                out.head("200 OK", "Content-Length: 1000")?;
                out.bytes(9, 0..1000)?;
                Ok(Then::Keep)
            }),
            TroubleKind::Changed,
        ),
        (
            "another start",
            Server::start(part("Content-Range: bytes 0-99/1000", 100)),
            TroubleKind::Changed,
        ),
        (
            "no place",
            Server::start(part("", 100)),
            TroubleKind::Changed,
        ),
        (
            "another size",
            Server::start(part("Content-Range: bytes 100-199/1001", 100)),
            TroubleKind::Changed,
        ),
        (
            "another tag",
            Server::start(part(
                "Content-Range: bytes 100-199/1000\nETag: \"two\"",
                100,
            )),
            TroubleKind::Changed,
        ),
        (
            "another length",
            Server::start(part("Content-Range: bytes 100-199/1000", 99)),
            TroubleKind::Changed,
        ),
        (
            "packed",
            Server::start(part(
                "Content-Range: bytes 100-199/1000\nContent-Encoding: br",
                100,
            )),
            TroubleKind::Unable,
        ),
        (
            "gone",
            start(|_, out| {
                out.head("404 Not Found", "Content-Length: 3")?;
                out.raw("no!")?;
                Ok(Then::Keep)
            }),
            TroubleKind::Status,
        ),
        (
            "beyond",
            start(|_, out| {
                out.head("416 No", "Content-Range: bytes */50\nContent-Length: 0")?;
                Ok(Then::Keep)
            }),
            TroubleKind::Status,
        ),
        (
            "busy",
            start(|_, out| {
                out.head("503 Busy", "Retry-After: 7\nContent-Length: 0")?;
                Ok(Then::Keep)
            }),
            TroubleKind::Status,
        ),
    ];
    for (name, server, kind) in cases {
        let mut rig = Rig::new();
        rig.open(1, None);
        let mut wish = Wish {
            from: 100,
            until: Some(200),
            size: Some(1000),
            ..Wish::new(server.url("/a"))
        };
        wish.request.same_as = "\"one\"".into();
        rig.draw(1, 1, wish);
        let (at, trouble) = rig.trouble(1);
        assert_eq!((at, trouble.kind), (100, kind), "{name}: {trouble:?}");
        if kind != TroubleKind::Unable {
            let answer = trouble.answer.unwrap();
            assert_eq!(answer.retry_after, if name == "busy" { 7 } else { 0 });
            assert_eq!(
                answer.ranges,
                answer.status == 206 && name != "no place",
                "{name}"
            );
        }
        rig.close(1);
        assert_eq!(fs::metadata(rig.path(1)).unwrap().len(), 0, "{name}");
        assert_eq!(server.asked()[0].header("if-range"), Some("\"one\""));
        assert!(
            !rig.seen
                .iter()
                .any(|report| matches!(report, VeinReport::Began { .. })),
            "{name}"
        );
    }
}

#[test]
fn a_file_is_known_by_its_date_or_by_a_tag_that_became_weak() {
    let date = "Wed, 21 Oct 2015 07:28:00 GMT";
    for (same_as, says, right) in [
        (date, "Last-Modified: Wed, 21 Oct 2015 07:28:00 GMT", true),
        (date, "Last-Modified: Wed, 21 Oct 2015 07:28:01 GMT", false),
        (date, "ETag: \"one\"", true),
        ("\"one\"", "ETag: W/\"one\"", true),
        ("\"one\"", "ETag: W/\"two\"", false),
        ("\"one\"", "", true),
    ] {
        let server = Server::start(move |asked, out| out.file_with(asked, 1, 1000, says));
        let mut rig = Rig::new();
        rig.open(1, Some(1000));
        let mut wish = Wish {
            from: 10,
            size: Some(1000),
            ..Wish::new(server.url("/a"))
        };
        wish.request.same_as = same_as.into();
        rig.draw(1, 1, wish);
        let (_, end) = rig.end(1);
        assert_eq!(end == End::Full, right, "{same_as} {says}: {end:?}");
    }
}

#[test]
fn what_came_before_a_break_is_kept_and_its_place_is_true() {
    for (then, kind) in [
        (Then::Close, TroubleKind::Cut),
        (Then::Reset, TroubleKind::Cut),
    ] {
        let server = Server::start(move |asked, out| {
            let range = out.file_head(asked, 10 * MB, "")?;
            out.bytes(3, range.start..range.start + 700_001)?;
            // So that a reset cannot overtake the bytes.
            sleep(Duration::from_millis(300));
            Ok(then)
        });
        let mut rig = Rig::new();
        rig.open(1, Some(10 * MB));
        rig.draw(
            1,
            1,
            Wish {
                from: 5,
                size: Some(10 * MB),
                ..Wish::new(server.url("/a"))
            },
        );
        let (at, trouble) = rig.trouble(1);
        assert_eq!((at, trouble.kind), (700_006, kind), "{trouble:?}");
        rig.close(1);
        rig.holds(1, 3, 5, at);
    }
}

/// A server that never said how many bytes come can still be caught at sending too few.
#[test]
fn an_end_that_came_too_early_is_no_end() {
    let server = Server::start(|_, out| {
        out.head(
            "206 Partial Content",
            "Content-Range: bytes 100-199/1000\nConnection: close",
        )?;
        out.bytes(3, 100..150)?;
        Ok(Then::Close)
    });
    let mut rig = Rig::new();
    rig.open(1, Some(1000));
    let wish = Wish {
        from: 100,
        until: Some(200),
        size: Some(1000),
        ..Wish::new(server.url("/a"))
    };
    rig.draw(1, 1, wish);
    let (at, trouble) = rig.trouble(1);
    assert_eq!((at, trouble.kind), (150, TroubleKind::Cut), "{trouble:?}");
    rig.close(1);
    rig.holds(1, 3, 100, 150);
}

#[test]
fn a_halt_does_not_wait_for_a_server() {
    let server = Server::start(|asked, out| {
        if asked.path == "/dumb" {
            return out.stall();
        }
        out.file_head(asked, MB, "")?;
        out.bytes(4, 0..1000)?;
        out.stall()
    });
    let mut rig = Rig::new();
    rig.open(1, Some(MB));
    rig.draw(1, 1, Wish::new(server.url("/dumb")));
    rig.draw(
        1,
        2,
        Wish {
            size: Some(MB),
            ..Wish::new(server.url("/a"))
        },
    );
    rig.reach(2, 1000);
    for (lane, place) in [(1, 0), (2, 1000)] {
        let start = Instant::now();
        rig.order(VeinOrder::Halt { flow: 1, lane });
        assert_eq!(rig.end(lane), (place, End::Halted));
        let took = start.elapsed();
        assert!(took < Duration::from_secs(1), "{took:?}");
    }
    // Both of these are over.
    rig.order(VeinOrder::Halt { flow: 1, lane: 1 });
    rig.order(VeinOrder::Trim {
        flow: 1,
        lane: 1,
        until: 5,
    });
    rig.order(VeinOrder::Halt { flow: 7, lane: 1 });
    rig.close(1);
    rig.order(VeinOrder::Trim {
        flow: 1,
        lane: 2,
        until: 5,
    });
    rig.open(2, None);
    rig.close(2);
    assert!(
        !rig.seen
            .iter()
            .any(|report| matches!(report, VeinReport::Trimmed { .. }))
    );
}

#[test]
fn a_trim_ends_a_lane_exactly_where_it_said() {
    let go = Arc::new(AtomicBool::new(false));
    let gone = Arc::clone(&go);
    let server = Server::start(move |asked, out| {
        let range = out.file_head(asked, MB, "")?;
        out.bytes(6, range.start..100_000)?;
        while !gone.load(Ordering::Relaxed) {
            sleep(Duration::from_millis(1));
        }
        out.bytes(6, 100_000..range.end)?;
        Ok(Then::Keep)
    });
    let mut rig = Rig::new();
    rig.open(1, Some(MB));
    rig.draw(
        1,
        1,
        Wish {
            size: Some(MB),
            ..Wish::new(server.url("/a"))
        },
    );
    rig.reach(1, 100_000);
    for (asked, answer) in [(700_000, 700_000), (200_001, 200_001), (900_000, 200_001)] {
        rig.order(VeinOrder::Trim {
            flow: 1,
            lane: 1,
            until: asked,
        });
        assert_eq!(trimmed(&mut rig, 1), answer);
    }
    go.store(true, Ordering::Relaxed);
    assert_eq!(rig.end(1), (200_001, End::Full));
    rig.close(1);
    rig.holds(1, 6, 0, 200_001);
    let file = fs::read(rig.path(1)).unwrap();
    assert!(file[200_001..].iter().all(|byte| *byte == 0));

    // Behind the place where the lane is, it ends there at once.
    go.store(false, Ordering::Relaxed);
    rig.open(2, Some(MB));
    rig.draw(
        2,
        2,
        Wish {
            size: Some(MB),
            ..Wish::new(server.url("/a"))
        },
    );
    rig.reach(2, 100_000);
    rig.order(VeinOrder::Trim {
        flow: 2,
        lane: 2,
        until: 5,
    });
    assert_eq!(trimmed(&mut rig, 2), 100_000);
    assert_eq!(rig.end(2), (100_000, End::Full));
    go.store(true, Ordering::Relaxed);

    // Before anything has come, and down to nothing.
    let dumb = Server::start(|_, out| out.stall());
    rig.draw(
        2,
        3,
        Wish {
            from: 50,
            ..Wish::new(dumb.url("/a"))
        },
    );
    rig.order(VeinOrder::Trim {
        flow: 2,
        lane: 3,
        until: 50,
    });
    assert_eq!(trimmed(&mut rig, 3), 50);
    assert_eq!(rig.end(3), (50, End::Full));
}

#[test]
fn bytes_land_where_the_order_says() {
    let server = Server::good(7, MB);
    let mut rig = Rig::new();
    fs::write(rig.path(1), [7; 50]).unwrap();
    rig.open(1, None);
    let wish = Wish {
        from: 5000,
        until: Some(6000),
        to: Some(10),
        size: Some(MB),
        ..Wish::new(server.url("/a"))
    };
    rig.draw(1, 1, wish);
    assert_eq!(rig.end(1), (6000, End::Full));
    rig.order(VeinOrder::Close {
        flow: 1,
        length: Some(500),
    });
    rig.wait(|report| (*report == VeinReport::Closed { flow: 1 }).then_some(()));
    assert!(rig.seen.contains(&VeinReport::Opened {
        flow: 1,
        length: 50
    }));
    let file = fs::read(rig.path(1)).unwrap();
    assert_eq!(file[..10], [7; 10]);
    assert_eq!(file[10..], crate::content(7, 5000, 5490));
}

#[test]
fn a_file_that_cannot_be_opened_ends_its_lanes_first() {
    let server = Server::good(1, 1000);
    let mut rig = Rig::new();
    fs::create_dir(rig.path(1)).unwrap();
    rig.open(1, None);
    rig.draw(1, 1, Wish::new(server.url("/a")));
    let trouble = rig.wait(|report| match report {
        VeinReport::Broken { flow: 1, trouble } => Some(trouble.clone()),
        _ => None,
    });
    assert!(
        matches!(trouble.kind, TroubleKind::Disk | TroubleKind::Denied),
        "{trouble:?}"
    );
    let ended = rig.seen.iter().any(|report| {
        matches!(
            report,
            VeinReport::Ended {
                lane: 1,
                at: 0,
                end: End::Halted,
                ..
            }
        )
    });
    // The lane is only there when its order came before the news.
    let drawn = rig.seen.len() > 1;
    assert_eq!(ended, drawn, "{:?}", rig.seen);
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_disk_is_said_after_all_lanes_have_ended() {
    let server = Server::good(1, MB);
    let mut rig = Rig::new();
    std::os::unix::fs::symlink("/dev/full", rig.path(1)).unwrap();
    rig.open(1, None);
    let waiting = Server::start(|_, out| out.stall());
    rig.draw(1, 2, Wish::new(waiting.url("/a")));
    rig.draw(
        1,
        1,
        Wish {
            size: Some(MB),
            ..Wish::new(server.url("/a"))
        },
    );
    let trouble = rig.wait(|report| match report {
        VeinReport::Broken { flow: 1, trouble } => Some(trouble.clone()),
        _ => None,
    });
    assert_eq!(trouble.kind, TroubleKind::DiskFull);
    for lane in [1, 2] {
        let ended = VeinReport::Ended {
            flow: 1,
            lane,
            at: 0,
            end: End::Halted,
        };
        assert!(rig.seen.contains(&ended), "{:?}", rig.seen);
    }
}

#[test]
fn space_is_taken_as_it_is_wanted() {
    let mut rig = Rig::new();
    let size = 3 * MB;
    for (flow, allocate, length) in [
        (1, Allocate::None, 0),
        (2, Allocate::Sparse, size),
        (3, Allocate::Full, size),
    ] {
        rig.open_with(flow, Some(size), allocate, vec![]);
        rig.close(flow);
        let found = fs::metadata(rig.path(flow)).unwrap();
        assert_eq!(found.len(), length);
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(found.blocks() * 512 >= size, allocate == Allocate::Full);
        }
    }
}

#[test]
fn what_survives_a_power_cut_names_every_lane_and_ended_ones_once() {
    let server = Server::start(|asked, out| {
        if asked.path == "/quick" {
            return out.file(asked, 8, 5000);
        }
        out.file_head(asked, MB, "")?;
        out.bytes(8, 0..4000)?;
        out.stall()
    });
    let mut rig = Rig::new();
    rig.open(1, Some(MB));
    rig.draw(1, 1, Wish::new(server.url("/quick")));
    rig.draw(
        1,
        2,
        Wish {
            size: Some(MB),
            ..Wish::new(server.url("/slow"))
        },
    );
    let kept = |rig: &mut Rig| {
        rig.wait(|report| match report {
            VeinReport::Kept(places) => Some(places.clone()),
            _ => None,
        })
    };
    let mut places: Vec<_> = kept(&mut rig)
        .iter()
        .map(|place| (place.lane, place.at))
        .collect();
    places.sort_unstable();
    assert_eq!(places, [(1, 5000), (2, 4000)]);
    // Nothing moves, so there is nothing to say until the other one ends.
    rig.order(VeinOrder::Halt { flow: 1, lane: 2 });
    let places = kept(&mut rig);
    assert_eq!((places.len(), places[0].lane, places[0].at), (1, 2, 4000));
    rig.close(1);
    sleep(Duration::from_millis(300));
    rig.drain();
    let count = rig
        .seen
        .iter()
        .filter(|report| matches!(report, VeinReport::Kept(_)))
        .count();
    assert_eq!(count, 2);
    assert_eq!(rig.seen.last(), Some(&VeinReport::Closed { flow: 1 }));
}

#[test]
fn a_connection_is_used_again_and_a_dead_one_is_replaced() {
    let server = Server::start(|asked, out| {
        let then = out.file(asked, 1, 10_000)?;
        Ok(if asked.path == "/last" {
            Then::Close
        } else {
            then
        })
    });
    let mut rig = Rig::new();
    rig.open(1, None);
    for (lane, path) in ["/a", "/b", "/last", "/c"].into_iter().enumerate() {
        let lane = lane as u64;
        rig.draw(
            1,
            lane,
            Wish {
                until: Some(5000),
                ..Wish::new(server.url(path))
            },
        );
        assert_eq!(rig.end(lane), (5000, End::Full));
        sleep(Duration::from_millis(50));
    }
    let connections: Vec<_> = server
        .asked()
        .iter()
        .map(|asked| asked.connection)
        .collect();
    assert_eq!(connections, [0, 0, 0, 1]);
}

#[test]
fn a_server_that_sends_too_much_is_cut_off_at_the_end() {
    let server = Server::start(|asked, out| {
        let (from, _) = asked.range().unwrap();
        // The head promises what was asked for, and more follows.
        out.head(
            "206 P",
            "Content-Length: 1000\nContent-Range: bytes 500-1499/9000",
        )?;
        out.bytes(1, from..from + 5000)?;
        Ok(Then::Keep)
    });
    let mut rig = Rig::new();
    rig.open(1, Some(9000));
    for lane in [1, 2] {
        rig.draw(
            1,
            lane,
            Wish {
                from: 500,
                until: Some(1500),
                size: Some(9000),
                ..Wish::new(server.url("/a"))
            },
        );
        assert_eq!(rig.end(lane), (1500, End::Full));
    }
    rig.close(1);
    rig.holds(1, 1, 500, 1500);
    let file = fs::read(rig.path(1)).unwrap();
    assert!(file[1500..].iter().all(|byte| *byte == 0));
    // Nobody knows what else is in that connection.
    assert_eq!(server.connections(), 2);
}

#[test]
fn a_host_that_is_dropped_closes_its_files() {
    let server = Server::start(|asked, out| {
        out.file_head(asked, MB, "")?;
        out.bytes(4, 0..1000)?;
        out.stall()
    });
    let mut rig = Rig::new();
    for flow in 1..4 {
        rig.open(flow, Some(MB));
        rig.draw(
            flow,
            flow,
            Wish {
                size: Some(MB),
                ..Wish::new(server.url("/a"))
            },
        );
        rig.reach(flow, 1000);
    }
    let start = Instant::now();
    drop(rig.host.take());
    assert!(start.elapsed() < Duration::from_secs(2));
    rig.drain();
    for flow in 1..4 {
        assert!(rig.seen.contains(&VeinReport::Closed { flow }));
        rig.holds(flow, 4, 0, 1000);
    }
}

#[test]
fn a_question_carries_what_the_order_says() {
    let server = Server::good(1, 100);
    let mut rig = Rig::new();
    rig.open(1, None);
    let mut wish = Wish {
        from: 3,
        until: Some(50),
        ..Wish::new(server.url("/a%20b?c=d#e"))
    };
    wish.request.user = "carmilla".into();
    wish.request.password = "styria".into();
    wish.request.referrer = "http://example.org/page".into();
    wish.request.headers = vec![
        Header {
            name: "Cookie".into(),
            value: "a=b".into(),
        },
        Header {
            name: "Range".into(),
            value: "bytes=0-".into(),
        },
        Header {
            name: "X-Evil".into(),
            value: "a\r\nHost: b".into(),
        },
    ];
    rig.draw(1, 1, wish);
    assert_eq!(rig.end(1), (50, End::Full));
    let asked = &server.asked()[0];
    assert_eq!(asked.line, "GET /a%20b?c=d HTTP/1.1");
    let host = format!("localhost:{}", server.port());
    for (name, value) in [
        ("Host", host.as_str()),
        ("Range", "bytes=3-49"),
        ("Cookie", "a=b"),
        ("Authorization", "Basic Y2FybWlsbGE6c3R5cmlh"),
        // Another site learns only from which one the link came.
        ("Referer", "http://example.org/"),
        ("User-Agent", "Test/1"),
        ("Accept-Encoding", "identity"),
    ] {
        assert_eq!(asked.header(name), Some(value));
    }
    assert_eq!(asked.header("X-Evil"), None);
}
