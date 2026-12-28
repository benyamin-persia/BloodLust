//! How fast the bytes come: silence, crawling servers and the limits.

use std::thread::sleep;
use std::time::{Duration, Instant};

use bloodlust_link::protocol::{Allocate, End, Network, TroubleKind, VeinOrder, VeinReport};

use crate::rig::{Rig, Wish, network};
use crate::server::{Server, Then};

const MB: u64 = 1024 * 1024;

/// Patience is for silence. A slow server may take as long as it likes.
#[test]
fn a_slow_server_is_not_given_up() {
    let server = Server::start(|asked, out| {
        for at in out.file_head(asked, 10, "")? {
            sleep(Duration::from_millis(400));
            out.bytes(4, at..at + 1)?;
        }
        Ok(Then::Keep)
    });
    let mut rig = Rig::with(Network {
        patience: 2,
        ..network()
    });
    rig.open(1, Some(10));
    let wish = Wish {
        size: Some(10),
        ..Wish::new(server.url("/a"))
    };
    rig.draw(1, 1, wish);
    assert_eq!(rig.end(1), (10, End::Full));
}

#[test]
fn a_server_that_falls_silent_is_given_up() {
    let server = Server::start(|asked, out| {
        if asked.path == "/dumb" {
            return out.stall();
        }
        out.file_head(asked, MB, "")?;
        out.bytes(4, 0..1000)?;
        out.stall()
    });
    let mut rig = Rig::with(Network {
        patience: 1,
        ..network()
    });
    rig.open(1, Some(MB));
    let start = Instant::now();
    for (lane, path, place) in [(1, "/dumb", 0), (2, "/a", 1000)] {
        rig.draw(
            1,
            lane,
            Wish {
                size: Some(MB),
                ..Wish::new(server.url(path))
            },
        );
        let (at, trouble) = rig.trouble(lane);
        assert_eq!((at, trouble.kind), (place, TroubleKind::Silence));
    }
    assert!(start.elapsed() >= Duration::from_secs(2));
}

#[test]
fn a_lane_that_crawls_shows_every_byte_soon() {
    let server = Server::start(|asked, out| {
        let range = out.file_head(asked, 100, "")?;
        for at in range {
            out.bytes(5, at..at + 1)?;
            if at == 10 {
                return out.stall();
            }
        }
        Ok(Then::Keep)
    });
    let mut rig = Rig::new();
    rig.open(1, Some(100));
    let start = Instant::now();
    rig.draw(
        1,
        1,
        Wish {
            size: Some(100),
            ..Wish::new(server.url("/a"))
        },
    );
    rig.reach(1, 11);
    assert!(start.elapsed() < Duration::from_secs(2));
    rig.holds(1, 5, 0, 11);
}

#[test]
fn limits_hold_for_all_lanes_together_and_change_at_once() {
    let server = Server::good(1, 1000 * MB);
    let mut rig = Rig::new();
    rig.order(VeinOrder::Limit {
        group: 4,
        rate: 4 * MB,
    });
    for flow in [1, 2] {
        rig.open_with(flow, None, Allocate::Sparse, vec![4]);
        for lane in 0..4 {
            rig.draw(
                flow,
                flow * 10 + lane,
                Wish {
                    from: lane * 200 * MB,
                    ..Wish::new(server.url("/a"))
                },
            );
        }
    }
    let total = |rig: &mut Rig| {
        rig.drain();
        let mut places = std::collections::HashMap::new();
        for report in &rig.seen {
            if let VeinReport::Moved(moved) = report {
                places.extend(
                    moved
                        .iter()
                        .map(|place| (place.lane, place.at % (200 * MB))),
                );
            }
        }
        places.values().sum::<u64>()
    };
    sleep(Duration::from_millis(500));
    let (before, start) = (total(&mut rig), Instant::now());
    sleep(Duration::from_secs(2));
    let (after, took) = (total(&mut rig), start.elapsed().as_secs_f64());
    #[expect(clippy::cast_precision_loss, reason = "small numbers")]
    let rate = (after - before) as f64 / took / MB as f64;
    assert!((2.0..5.0).contains(&rate), "{rate} MB/s");

    // A snail's pace, under which a lane would wait for minutes, and then none.
    rig.order(VeinOrder::Limit {
        group: 0,
        rate: 100,
    });
    sleep(Duration::from_millis(300));
    rig.order(VeinOrder::Limit { group: 0, rate: 0 });
    rig.order(VeinOrder::Limit { group: 4, rate: 0 });
    let (before, start) = (total(&mut rig), Instant::now());
    while total(&mut rig) < before + 50 * MB {
        assert!(start.elapsed() < Duration::from_secs(5));
        sleep(Duration::from_millis(20));
    }
}

/// The lane may take 512 bytes every 2.56 seconds, which is longer than a server may be silent, and
/// these always come half a second after it began to wait for them.
#[test]
fn waiting_for_a_share_is_not_silence() {
    let server = Server::start(|asked, out| {
        out.file_head(asked, 4 * 512, "")?;
        for part in 0..4 {
            sleep(Duration::from_millis(if part == 0 { 500 } else { 2560 }));
            out.bytes(1, part * 512..(part + 1) * 512)?;
        }
        Ok(Then::Keep)
    });
    let mut rig = Rig::with(Network {
        patience: 2,
        ..network()
    });
    rig.order(VeinOrder::Limit {
        group: 0,
        rate: 200,
    });
    rig.open(1, Some(4 * 512));
    rig.draw(1, 1, Wish::new(server.url("/a")));
    assert_eq!(rig.end(1), (4 * 512, End::Full));
    rig.close(1);
    rig.holds(1, 1, 0, 4 * 512);
}
