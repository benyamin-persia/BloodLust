//! Random orders against a random server. Whatever happens, a report never promises a byte that is
//! not in the file, and no byte is written that no lane was sent for.

use std::collections::HashMap;
use std::fs::File;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;

use bloodlust_link::protocol::{End, VeinOrder, VeinReport};

use crate::content;
use crate::rig::{Rig, Wish};
use crate::server::{Server, Then};

/// Numbers that look random and are the same each time (xorshift).
struct Dice(u64);

impl Dice {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// Below `sides`.
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 8) % sides
    }
}

/// A server on a bad day: each answer goes wrong in one of many ways, or well.
fn moody(seed: u64, size: u64) -> Server {
    let dice = Mutex::new(Dice::new(seed + 1000));
    Server::start(move |asked, out| {
        let roll = |sides| dice.lock().unwrap().roll(sides);
        let (mood, stop, pause) = (roll(12), roll(size), roll(20));
        match mood {
            0 => {
                out.head("200 OK", &format!("Content-Length: {size}"))?;
                out.bytes(seed + 1, 0..size)?;
            }
            1 => {
                out.head("503 Busy", "Content-Length: 0")?;
            }
            2 => {
                out.head(
                    "206 P",
                    &format!("Content-Length: 9\nContent-Range: bytes 1-9/{size}"),
                )?;
                out.bytes(seed + 1, 0..9)?;
            }
            3 => return Ok(Then::Reset),
            4..7 => {
                let range = out.file_head(asked, size, "")?;
                let cut = range.end.min(range.start + stop / 4);
                out.bytes(seed, range.start..cut)?;
                return Ok(if mood == 4 { Then::Reset } else { Then::Close });
            }
            7..10 => {
                // In small pieces, with waits.
                let range = out.file_head(asked, size, "")?;
                let mut at = range.start;
                while at < range.end {
                    let until = range.end.min(at + 1 + stop / 8);
                    out.bytes(seed, at..until)?;
                    sleep(Duration::from_millis(pause));
                    at = until;
                }
            }
            _ => return out.file(asked, seed, size),
        }
        Ok(Then::Keep)
    })
}

/// What a lane was sent for, and what is known of it.
#[derive(Clone, Copy, Debug)]
struct Sent {
    from: u64,
    until: u64,
    /// The last place that was reported.
    at: u64,
    begun: bool,
}

struct Game {
    dice: Dice,
    seed: u64,
    size: u64,
    rig: Rig,
    server: Server,
    file: File,
    lanes: HashMap<u64, Sent>,
    /// Nobody was sent for these yet, or whoever was has given up.
    idle: Vec<(u64, u64)>,
    drawn: u64,
}

const FLOW: u64 = 1;
/// So many bytes at the start of the file are never asked for.
const TABOO: u64 = 1000;

impl Game {
    fn new(seed: u64) -> Self {
        let mut dice = Dice::new(seed);
        let size = TABOO + 1 + dice.roll(2_000_000);
        let mut rig = Rig::new();
        rig.open(FLOW, Some(size));
        rig.wait(|report| matches!(report, VeinReport::Opened { .. }).then_some(()));
        Self {
            file: File::open(rig.path(FLOW)).unwrap(),
            dice,
            seed,
            size,
            server: moody(seed, size),
            rig,
            lanes: HashMap::new(),
            idle: vec![(TABOO, size)],
            drawn: 0,
        }
    }

    fn play(mut self) {
        while !(self.idle.is_empty() && self.lanes.is_empty()) {
            self.order();
            let report = self.rig.wait(|report| Some(report.clone()));
            self.hear(report);
        }
        self.rig.close(FLOW);
        self.rig.holds(FLOW, self.seed, TABOO, self.size);
        assert_eq!(
            self.read(0, TABOO),
            vec![0; usize::try_from(TABOO).unwrap()]
        );
        assert_eq!(self.file.metadata().unwrap().len(), self.size);
    }

    /// Sends lanes for all that is idle, and then pulls at one of them.
    fn order(&mut self) {
        while let Some((from, until)) = self.idle.pop() {
            let until = if until - from > 1000 && self.dice.roll(2) == 0 {
                let middle = from + 1 + self.dice.roll(until - from - 1);
                self.idle.push((middle, until));
                middle
            } else {
                until
            };
            self.drawn += 1;
            let wish = Wish {
                from,
                until: Some(until),
                size: Some(self.size),
                ..Wish::new(self.server.url("/a"))
            };
            self.rig.draw(FLOW, self.drawn, wish);
            let sent = Sent {
                from,
                until,
                at: from,
                begun: false,
            };
            self.lanes.insert(self.drawn, sent);
            if self.lanes.len() > 12 {
                break;
            }
        }
        // Lanes that have ended get orders too, as it goes when two messages cross.
        let lane = 1 + self.dice.roll(self.drawn.max(1));
        match self.dice.roll(8) {
            0 => self.rig.order(VeinOrder::Halt { flow: FLOW, lane }),
            1..4 => {
                let until = self.dice.roll(self.size);
                self.rig.order(VeinOrder::Trim {
                    flow: FLOW,
                    lane,
                    until,
                });
            }
            _ => {}
        }
    }

    fn hear(&mut self, report: VeinReport) {
        match report {
            VeinReport::Began { lane, answer, .. } => {
                let sent = self.lanes.get_mut(&lane).expect("it has not ended");
                assert!(!sent.begun && answer.status == 206);
                sent.begun = true;
            }
            VeinReport::Moved(places) => {
                for place in places {
                    let sent = self.lanes[&place.lane];
                    assert!(sent.begun);
                    self.came(place.lane, place.at);
                }
            }
            VeinReport::Trimmed { lane, until, .. } => {
                let sent = self.lanes.get_mut(&lane).expect("it has not ended");
                assert!((sent.at..=sent.until).contains(&until));
                if until < sent.until {
                    self.idle.push((until, sent.until));
                    sent.until = until;
                }
            }
            VeinReport::Ended { lane, at, end, .. } => {
                self.came(lane, at);
                let sent = self.lanes.remove(&lane).unwrap();
                assert_eq!(end == End::Full, at == sent.until, "{sent:?} {at} {end:?}");
                if at < sent.until {
                    self.idle.push((at, sent.until));
                }
            }
            VeinReport::Kept(places) => assert_ne!(places, []),
            other => panic!("{other:?}"),
        }
    }

    /// The lane says that it is at this place, so all before it has to be in the file.
    fn came(&mut self, lane: u64, at: u64) {
        let sent = self.lanes.get_mut(&lane).expect("it has not ended");
        assert!((sent.at..=sent.until).contains(&at), "{sent:?} {at}");
        sent.at = at;
        let from = sent.from;
        assert!(
            self.read(from, at) == content(self.seed, from, at),
            "{from} {at}"
        );
    }

    fn read(&self, from: u64, until: u64) -> Vec<u8> {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = &self.file;
        let mut bytes = vec![0; usize::try_from(until - from).unwrap()];
        file.seek(SeekFrom::Start(from)).unwrap();
        file.read_exact(&mut bytes).unwrap();
        bytes
    }
}

#[test]
fn whatever_happens_the_file_is_what_the_reports_say() {
    for seed in 0..60 {
        println!("seed {seed}");
        Game::new(seed).play();
    }
}
