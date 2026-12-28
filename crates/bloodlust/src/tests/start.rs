//! The first download starts and the last one ends, looked at frame by frame. What the core says
//! comes as in the program, with its motion.

use std::collections::HashMap;

use bloodlust_link::protocol::{Beat, Download, Event, Id, Pulse, Status};
use rune::ElementInfo;

use super::familiar::familiar_with;
use super::hands::Hands;
use super::{FRAME, nothing_runs};
use crate::bridge::Incoming;

const LARGE: (f32, f32) = (1600.0, 1000.0);
const NARROW: (f32, f32) = (480.0, 640.0);
/// Longer than any change takes, in frames.
const CHANGE: usize = 30;
/// From one that takes hardly any room to one that takes much, and back.
const SPEEDS: [u64; 5] = [0, 55_000_000, 9_900, 126_700_000, 1];

fn hear(hands: &Hands, event: Event) {
    let bridge = hands.0.state.bridge.as_ref().unwrap();
    bridge.say(Incoming::Event(event));
}

fn becomes(hands: &Hands, id: Id, status: Status) {
    let own = Download {
        status,
        ..(*hands.0.state.core.downloads[&id]).clone()
    };
    let (changed, gone) = (vec![own], Vec::new());
    hear(hands, Event::Downloads { changed, gone });
}

fn runs(hands: &Hands, id: Id, speed: u64) {
    let beat = Beat {
        id,
        speed,
        done: speed,
        left: Some(speed / 1000),
        ..Beat::default()
    };
    let pulse = Pulse {
        speed,
        running: 1,
        beats: vec![beat],
        done: 1,
        size: speed * 100,
        ..Pulse::default()
    };
    hear(hands, Event::Pulse(pulse));
}

/// All that can be read below the element with this key, what fades away as well.
fn texts(hands: &Hands, key: &str) -> Vec<ElementInfo> {
    let mut all = hands.0.elements();
    all.retain(|el| {
        let said = el.text.as_deref().is_some_and(|text| !text.is_empty());
        said && el.path.split('/').any(|part| part == key)
    });
    all
}

/// How wide the text is for the eye: it is written whole, however wide its box is by now.
fn wide(el: &ElementInfo) -> f32 {
    el.text_size.unwrap()[0]
}

/// One number with its unit beside it, and one line of words under them.
fn is_whole(hands: &Hands, when: &str) {
    let all = texts(hands, "altar");
    let told: Vec<_> = all
        .iter()
        .map(|el| (&el.text, el.rect, el.exiting))
        .collect();
    let one = |is: &dyn Fn(&str) -> bool| {
        let mut own = all.iter().filter(|el| el.text.as_deref().is_some_and(is));
        let first = own.next();
        assert!(first.is_some() && own.next().is_none(), "{when}: {told:?}");
        first.unwrap()
    };
    let number = one(&|text| text.parse::<f32>().is_ok());
    let unit = one(&|text| text.ends_with("B/s"));
    let words = one(&|text| text.ends_with("running"));
    for tab in texts(hands, "#!hunt%2Ffilter") {
        assert!((tab.rect[2] - tab.target[2]).abs() < 0.5, "{when}: {tab:?}");
    }
    let gap = unit.rect[0] - (number.rect[0] + wide(number));
    assert!((4.0..=12.0).contains(&gap), "{when}, {gap}: {told:?}");
    let under = words.rect[1] - (number.rect[1] + number.rect[3]);
    assert!((-0.5..=8.0).contains(&under), "{when}, {under}: {told:?}");
}

#[test]
fn the_head_stands_still_while_the_first_one_starts_and_the_last_one_ends() {
    for (scene, size) in [
        ("hunt-alone", LARGE),
        ("hunt-alone", NARROW),
        ("table", LARGE),
    ] {
        let mut hands = Hands::on(scene, size);
        hands.0.update(|state, _| nothing_runs(state));
        hands.pass();
        is_whole(&hands, "at rest");
        let look = |hands: &mut Hands, what: &str| {
            for frame in 0..CHANGE {
                hands.0.frame(FRAME);
                is_whole(hands, &format!("{scene} {size:?}, {what}, frame {frame}"));
            }
        };
        for first in &SPEEDS[..2] {
            becomes(&hands, 1, Status::Running);
            runs(&hands, 1, *first);
            look(&mut hands, &format!("start with {first}"));
            for speed in SPEEDS {
                runs(&hands, 1, speed);
                look(&mut hands, &format!("at {speed}"));
            }
            runs(&hands, 1, *first);
            look(&mut hands, "before the end");
            becomes(&hands, 1, Status::Paused);
            hear(&hands, Event::Pulse(Pulse::default()));
            look(&mut hands, "end");
        }
    }
}

/// A number that glides lies on what stands beside it.
#[test]
fn numbers_that_change_are_at_their_places_at_once() {
    let mut windows: Vec<(String, Hands)> = ["hunt", "table", "grid", "details", "crypt"]
        .into_iter()
        .map(|scene| (scene.to_owned(), Hands::on(scene, LARGE)))
        .collect();
    windows.push(("familiar".to_owned(), familiar_with("hunt")));
    for (name, mut hands) in windows {
        for speed in SPEEDS {
            // Something that comes with motion, in the same frame.
            becomes(&hands, 1, Status::Running);
            runs(&hands, 1, speed);
            for frame in 0..5 {
                hands.0.frame(FRAME);
                for el in hands.0.elements() {
                    let said = el.text.as_deref().is_some_and(|text| !text.is_empty());
                    let off = el
                        .rect
                        .iter()
                        .zip(el.target)
                        .any(|(a, b)| (a - b).abs() > 0.5);
                    assert!(
                        !said || !off,
                        "{name} at {speed}, frame {frame}: {:?} {:?} {:?}",
                        el.text,
                        el.rect,
                        el.target
                    );
                }
            }
        }
    }
}

/// Its numbers are there at once, but not before it.
#[test]
fn what_is_in_a_row_that_moves_goes_with_it() {
    for (scene, way) in [("hunt", 1), ("table", 1), ("grid", 0)] {
        let mut hands = Hands::on(scene, LARGE);
        hands.pass();
        let (changed, gone) = (Vec::new(), vec![1]);
        let off = |hands: &Hands| {
            let row = hands.0.elements();
            let row = row.iter().find(|el| el.key.as_deref() == Some("row/2"));
            let row = row.unwrap().rect;
            let all = texts(hands, "#!row%2F2").into_iter();
            let all: Vec<f32> = all.map(|el| el.rect[way] - row[way]).collect();
            (row[way], all)
        };
        let (from, before) = off(&hands);
        assert!(before.len() > 3, "{scene}: {before:?}");
        hear(&hands, Event::Downloads { changed, gone });
        let mut moved = 0;
        for _ in 0..CHANGE {
            runs(&hands, 2, SPEEDS[1]);
            hands.0.frame(FRAME);
            let (at, now) = off(&hands);
            moved += usize::from((at - from).abs() > 1.0);
            let same = before.iter().zip(&now).all(|(a, b)| (a - b).abs() < 0.6);
            assert!(same, "{scene}: {before:?} {now:?}");
        }
        assert!(moved > 0);
    }
}

/// Status and pulse come in any order, in one frame or in several, and other pulses between them.
const ORDERS: [&[&str]; 6] = [
    &["status", "pulse"],
    &["pulse", "status"],
    &["status", "frame", "pulse"],
    &["pulse", "frame", "status"],
    &["status", "rest", "pulse"],
    &["pulse", "rest", "status"],
];

/// The room of a text below an element, by the element and the text.
type Rooms = HashMap<(String, String), f32>;

/// Numbers and their units have their own size, or stand in cells that keep theirs.
fn has_its_room(hands: &Hands, rooms: &mut Rooms, when: &str) {
    for el in hands.0.elements() {
        // Names and words take the room that is left beside them.
        let own = ["#!rail%2Fpulse", "#!hunt%2Ftold"];
        let own = !el.truncate || el.path.split('/').any(|part| own.contains(&part));
        let (Some(text), true) = (&el.text, own && el.role == "text" && !el.exiting) else {
            continue;
        };
        let (path, room) = (&el.path, el.target[2]);
        assert!(wide(&el) < room + 0.5, "{when}: {text:?} in {room}, {path}");
        let place = path.rsplit_once('/').map_or("", |(place, _)| place);
        let first = *rooms.entry((place.into(), text.clone())).or_insert(room);
        let same = (first - room).abs() < 0.5;
        assert!(same, "{when}: {text:?} in {room}, not {first}, {path}");
    }
}

/// The view may come to a text that it has said before, while the window said another one meanwhile.
#[test]
fn a_number_takes_its_own_room_in_whatever_order_it_changes() {
    for name in [
        "hunt-alone",
        "table",
        "grid",
        "details",
        "crypt",
        "familiar",
    ] {
        let mut hands = match name {
            "familiar" => familiar_with("hunt-alone"),
            _ => Hands::on(name, LARGE),
        };
        hands.0.update(|state, _| nothing_runs(state));
        hands.pass();
        let mut rooms = Rooms::new();
        let status = |on| if on { Status::Running } else { Status::Paused };
        let ways = ORDERS.iter().flat_map(|order| {
            let speeds = [0, 5_800_000, 1_300_000].into_iter();
            speeds.flat_map(move |speed| [(order, speed, true), (order, speed, false)])
        });
        for (order, speed, on) in ways {
            for step in *order {
                match *step {
                    "status" => becomes(&hands, 1, status(on)),
                    "pulse" if on => runs(&hands, 1, speed),
                    "pulse" => hear(&hands, Event::Pulse(Pulse::default())),
                    "frame" => {
                        hands.0.frame(FRAME);
                    }
                    _ => hands.pass(),
                }
            }
            hands.pass();
            let when = format!("{name}, {order:?}, {speed}, {on}");
            has_its_room(&hands, &mut rooms, &when);
            if on {
                runs(&hands, 1, 55_000_000);
                hands.pass();
                has_its_room(&hands, &mut rooms, &format!("{when}, later"));
            }
        }
    }
}
