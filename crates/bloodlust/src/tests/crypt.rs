//! The Crypt under the hands of a person.

use bloodlust_link::protocol::{Event, Msg};
use rune::{Key, Mods};

use super::hands::Hands;
use crate::app::Page;

const WIDE: (f32, f32) = (1280.0, 800.0);

fn cursor(hands: &Hands) -> Option<u64> {
    hands.0.state.selection.cursor()
}

/// Everyone can move and delete files while the window looks elsewhere.
#[test]
fn it_looks_for_the_files_whenever_it_is_opened() {
    let mut hands = Hands::on("hunt", WIDE);
    hands.press("rail/crypt");
    assert_eq!(hands.0.state.page, Page::Crypt);
    // The panel of the Hunt is closed with it.
    let watch = Msg::Watch { id: None };
    assert_eq!(hands.sent(), [watch, Msg::LookForFiles]);
}

#[test]
fn the_list_is_cleared_and_then_there_is_nothing_to_clear() {
    let mut hands = Hands::on("crypt", WIDE);
    hands.press("crypt/clear");
    assert_eq!(hands.sent(), [Msg::ClearFinished]);
    let gone = hands.0.state.list.shown().to_vec();
    let changed = Vec::new();
    hands
        .0
        .update(|state, _| _ = state.apply(Event::Downloads { changed, gone }));
    hands.pass();
    assert!(!hands.has("crypt/clear"));
}

#[test]
fn a_missing_file_can_be_downloaded_again() {
    let mut hands = Hands::on("crypt-missing", WIDE);
    hands.press("act/101");
    assert_eq!(hands.sent(), [Msg::Restart { ids: vec![101] }]);
}

/// The keys go where the eye goes: to the niche above, below and beside.
#[test]
fn the_arrows_go_through_the_wall() {
    let mut hands = Hands::on("crypt", (1920.0, 1080.0));
    hands.press("row/100");
    let spots = |hands: &Hands| {
        let all = hands.0.elements();
        let of = |id: u64| {
            let key = format!("row/{id}");
            all.iter()
                .find(|el| el.key.as_deref() == Some(&key))
                .map(|el| el.rect)
        };
        cursor(hands).and_then(of).unwrap()
    };
    let start = spots(&hands);
    hands.key(Key::Right, Mods::NONE);
    let beside = spots(&hands);
    assert!(beside[0] > start[0] && (beside[1] - start[1]).abs() < 1.0);
    hands.key(Key::Down, Mods::NONE);
    let below = spots(&hands);
    assert!((below[0] - beside[0]).abs() < 1.0 && below[1] > beside[1]);
    hands.key(Key::Up, Mods::NONE);
    hands.key(Key::Left, Mods::NONE);
    assert_eq!(cursor(&hands), Some(100));
}

#[test]
fn the_search_finds_what_is_finished_and_nothing_else() {
    let mut hands = Hands::on("crypt", WIDE);
    hands.write("hunt/search", "elisabeth");
    assert_eq!(hands.0.state.list.shown(), [109]);
    assert!(hands.has("row/109") && !hands.has("row/100"));
}

/// The columns follow the window, and the wall never leaves it.
#[test]
fn the_wall_follows_the_window() {
    for wide in [480.0_f32, 760.0, 1000.0, 1280.0, 1920.0, 2560.0] {
        let hands = Hands::on("crypt-many", (wide, 800.0));
        let all = hands.0.elements();
        let niches: Vec<_> = all
            .iter()
            .filter(|el| el.role == "option")
            .map(|el| el.rect)
            .collect();
        let wall = all
            .iter()
            .find(|el| {
                el.key
                    .as_deref()
                    .is_some_and(|key| key.starts_with("crypt/list/"))
            })
            .unwrap()
            .rect;
        let right = niches.iter().map(|at| at[0] + at[2]).fold(0.0, f32::max);
        let free = wall[0] + wall[2] - right;
        assert!((0.0..2.0).contains(&free), "{wide}: {free} are left");
    }
}
