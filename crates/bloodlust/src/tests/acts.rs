//! What an act is about: the downloads that the person had before them, and never others.

use bloodlust_link::protocol::{Download, Event, Id, Msg, Status};
use rune::{Key, Mods};

use super::hands::Hands;
use crate::app::Page;
use crate::keys::Command;
use crate::list::select::Reach;
use crate::list::{Filter, Sort};

const LARGE: (f32, f32) = (1600.0, 1000.0);
const MENU: [f32; 2] = [600.0, 300.0];
const SHIFT: Mods = Mods {
    shift: true,
    ..Mods::NONE
};
const ALT: Mods = Mods {
    alt: true,
    ..Mods::NONE
};

/// These come to a good end.
fn finish(hands: &mut Hands, ids: &[Id]) {
    hands.0.update(|state, _| {
        let ended = |id| Download {
            status: Status::Finished,
            ..(*state.core.downloads[id]).clone()
        };
        let changed = ids.iter().map(ended).collect();
        let gone = Vec::new();
        state.apply(Event::Downloads { changed, gone });
    });
    hands.pass();
}

/// These go off the list.
fn lose(hands: &mut Hands, gone: &[Id]) {
    hands.0.update(|state, _| {
        let (changed, gone) = (Vec::new(), gone.to_vec());
        state.apply(Event::Downloads { changed, gone });
    });
    hands.pass();
}

/// The menu is open on 1, in a list of those that run.
fn with_menu() -> Hands {
    let mut hands = Hands::on("hunt", LARGE);
    hands.0.update(|state, _| {
        state.filter(Filter::Running);
        state.choose_for_menu(1, MENU);
    });
    hands.pass();
    assert_eq!(hands.0.state.list.shown(), [1, 2, 3]);
    hands.sent();
    hands
}

#[test]
fn a_menu_stays_about_what_it_was_opened_for() {
    for (line, done) in [
        (
            "Remove from the list",
            Msg::Remove {
                ids: vec![1],
                files: false,
            },
        ),
        ("Start over", Msg::Restart { ids: vec![1] }),
    ] {
        let mut hands = with_menu();
        finish(&mut hands, &[1]);
        hands.sent();
        hands.choose(line);
        assert_eq!(hands.sent(), [done]);
    }
    let mut hands = with_menu();
    finish(&mut hands, &[1]);
    hands.choose("Remove with its file");
    hands.sent();
    hands.press("ask/remove");
    let (ids, files) = (vec![1], true);
    assert_eq!(hands.sent(), [Msg::Remove { ids, files }]);
}

/// The next menu in its place is about the same.
#[test]
fn a_queue_or_a_category_is_for_what_the_menu_was_opened_for() {
    for (line, own, done) in [
        (
            "Move to a queue",
            "Night",
            Msg::SetQueue {
                ids: vec![1],
                queue: Some(1),
            },
        ),
        (
            "Put in a category",
            "No category",
            Msg::SetCategory {
                ids: vec![1],
                category: None,
            },
        ),
    ] {
        let mut hands = with_menu();
        hands.choose(line);
        finish(&mut hands, &[1]);
        hands.sent();
        hands.choose(own);
        assert_eq!(hands.sent(), [done]);
    }
}

/// Whoever is about to press a line finds it where it was.
#[test]
fn the_lines_of_an_open_menu_stay() {
    let mut hands = with_menu();
    let before = hands.lines();
    finish(&mut hands, &[1]);
    assert_eq!(hands.lines(), before);
}

#[test]
fn a_menu_and_a_question_go_with_the_last_that_they_are_about() {
    let mut hands = with_menu();
    lose(&mut hands, &[1]);
    assert!(!hands.has("rows/menu"));

    let mut hands = Hands::on("hunt", LARGE);
    hands.press("row/1");
    hands
        .0
        .update(|state, _| state.selection.press(2, Reach::Toggle, &[]));
    hands.key(Key::Delete, SHIFT);
    lose(&mut hands, &[2]);
    hands.sent();
    assert!(hands.has("ask/remove"));
    lose(&mut hands, &[1]);
    assert!(!hands.has("ask/remove"));

    hands.press("row/3");
    hands.key(Key::Function(2), Mods::NONE);
    assert!(hands.has("edit/save"));
    lose(&mut hands, &[3]);
    assert!(!hands.has("edit/save"));
}

#[test]
fn a_question_leaves_out_what_is_gone() {
    let mut hands = Hands::on("hunt", LARGE);
    hands.press("row/1");
    hands
        .0
        .update(|state, _| state.selection.press(2, Reach::Toggle, &[]));
    hands.key(Key::Delete, SHIFT);
    lose(&mut hands, &[2]);
    hands.sent();
    hands.press("ask/remove");
    let (ids, files) = (vec![1], true);
    assert_eq!(hands.sent(), [Msg::Remove { ids, files }]);
}

/// The hand is on its way to the key as the download ends and leaves the list.
#[test]
fn no_key_is_about_the_neighbour_of_one_that_has_left() {
    for (key, mods) in [
        (Key::Delete, Mods::NONE),
        (Key::Delete, SHIFT),
        (Key::Text(" ".to_owned()), Mods::NONE),
        (Key::Function(2), Mods::NONE),
        (Key::Up, ALT),
    ] {
        let mut hands = Hands::on("hunt", LARGE);
        hands.0.update(|state, _| state.filter(Filter::Running));
        hands.pass();
        hands.press("row/2");
        assert_eq!(hands.0.state.chosen(), [2]);
        finish(&mut hands, &[2]);
        hands.sent();
        hands.key(key.clone(), mods);
        assert_eq!(hands.sent(), [], "{key:?}");
        assert!(hands.0.state.ask.is_none(), "{key:?}");
    }
}

/// The arrows go on from the gap that it left.
#[test]
fn the_arrows_go_on_from_where_one_has_left() {
    for (key, next) in [(Key::Down, 3), (Key::Up, 1)] {
        let mut hands = Hands::on("hunt", LARGE);
        hands.0.update(|state, _| state.filter(Filter::Running));
        hands.pass();
        hands.press("row/2");
        assert_eq!(hands.0.state.chosen(), [2]);
        finish(&mut hands, &[2]);
        assert_eq!(hands.0.state.chosen(), [0; 0]);
        hands.key(key, Mods::NONE);
        assert_eq!(hands.0.state.chosen(), [next]);
    }
}

/// Words, sign and act are of one mind about all that are chosen.
#[test]
fn a_menu_says_what_it_does() {
    let pause = |ids| Some(("Pause", Msg::Pause { ids }));
    let resume = |ids| Some(("Resume", Msg::Resume { ids }));
    // 1 runs, 4 waits, 5 is paused, 6 has failed, 8 is finished.
    for (chosen, told) in [
        (&[1][..], pause(vec![1])),
        (&[4], pause(vec![4])),
        (&[5], resume(vec![5])),
        (&[6], resume(vec![6])),
        (&[8], None),
        (&[1, 5], pause(vec![1, 5])),
        (&[5, 1], pause(vec![1, 5])),
        (&[1, 8], pause(vec![1, 8])),
        (&[5, 8], resume(vec![5, 8])),
        (&[8, 5], resume(vec![5, 8])),
    ] {
        let mut hands = Hands::on("hunt", LARGE);
        hands.0.update(|state, _| {
            state.selection.clear();
            for id in chosen {
                state.selection.press(*id, Reach::Toggle, &[]);
            }
            let last = chosen.last().unwrap();
            state.choose_for_menu(*last, MENU);
        });
        hands.pass();
        hands.sent();
        let lines = hands.lines();
        let both = lines
            .iter()
            .filter(|line| *line == "Pause" || *line == "Resume");
        let both: Vec<&str> = both.map(|line| &**line).collect();
        assert_eq!(
            both,
            Vec::from_iter(told.as_ref().map(|(word, _)| *word)),
            "{chosen:?}"
        );
        // The key does the same.
        if let Some((word, act)) = told {
            hands.choose(word);
            assert_eq!(hands.sent(), std::slice::from_ref(&act), "{chosen:?}");
            hands.0.update(|state, tx| state.run(Command::Toggle, tx));
            assert_eq!(hands.sent(), [act], "{chosen:?}");
        }
    }
}

/// How the Hunt is sorted is no matter to a queue.
#[test]
fn a_queue_can_be_ordered_while_the_hunt_is_sorted_by_name() {
    let mut hands = Hands::on("covens", LARGE);
    hands.0.update(|state, _| {
        state.page = Page::Hunt;
        state.sort(Sort::Name);
        state.go(Page::Covens);
    });
    hands.pass();
    hands.sent();
    hands.carry("row/2", "row/4", 20.0);
    let (ids, before) = (vec![2], Some(5));
    assert_eq!(hands.sent(), [Msg::Reorder { ids, before }]);
}

/// The queue shows 2, 3, 4, 5, 7 and 8 of nine.
#[test]
fn one_step_is_one_among_the_rows_that_are_seen() {
    for (id, key, before) in [(7, Key::Up, 5), (5, Key::Down, 8), (3, Key::Down, 5)] {
        let mut hands = Hands::on("covens", LARGE);
        assert_eq!(hands.0.state.list.shown(), [2, 3, 4, 5, 7, 8]);
        hands.press(&format!("row/{id}"));
        hands.sent();
        hands.key(key, ALT);
        let (ids, before) = (vec![id], Some(before));
        assert_eq!(hands.sent(), [Msg::Reorder { ids, before }]);
    }
}

/// One was taken out of the choice again. It was touched last, and is not chosen.
#[test]
fn an_act_for_one_is_for_a_chosen_one() {
    let mut hands = Hands::on("hunt", LARGE);
    hands.press("row/1");
    hands.0.update(|state, _| {
        state.selection.press(2, Reach::Toggle, &[]);
        state.selection.press(2, Reach::Toggle, &[]);
        state.watch();
    });
    hands.pass();
    hands.key(Key::Function(2), Mods::NONE);
    let name = hands.0.accessibility_tree().nodes;
    let name = name.iter().find(|(_, el)| el.label() == Some("Name"));
    let told = name.unwrap().1.value().unwrap();
    assert_eq!(told, "Nosferatu (1922) restored, 2160p.mkv");
}

/// Whether the hand was on the row or in its menu before.
#[test]
fn space_is_heard_after_a_press_and_after_a_menu() {
    let space = || Key::Text(" ".to_owned());
    let pause = Msg::Pause { ids: vec![2] };
    let mut hands = Hands::on("hunt", LARGE);
    hands.press("row/2");
    hands.sent();
    hands.key(space(), Mods::NONE);
    assert_eq!(hands.sent(), std::slice::from_ref(&pause));
    hands.press_right("row/2");
    hands.choose("Pause");
    hands.sent();
    hands.key(space(), Mods::NONE);
    assert_eq!(hands.sent(), [pause]);
}

/// What goes while it is held is not in the hand any more.
#[test]
fn only_what_is_still_there_is_dropped() {
    for (gone, sent) in [
        (
            &[1][..],
            vec![Msg::SetCategory {
                ids: vec![2],
                category: Some(3),
            }],
        ),
        (&[1, 2], Vec::new()),
    ] {
        let mut hands = Hands::on("hunt", LARGE);
        hands.press("row/1");
        hands.0.update(|state, _| {
            let shown = state.list.shown().to_vec();
            state.selection.press(2, Reach::Toggle, &shown);
        });
        hands.pass();
        hands.sent();
        let ([x, y], to) = (hands.at("row/2"), hands.at("category/3"));
        hands.0.pointer_move(x, y);
        hands.0.pointer_down(x, y);
        for [x, y] in [[x - 40.0, y], to, to] {
            hands.0.pointer_move(x, y);
            hands.0.frame(0.02);
        }
        lose(&mut hands, gone);
        hands.sent();
        hands.0.pointer_up(to[0], to[1]);
        hands.pass();
        assert_eq!(hands.sent(), sent, "{gone:?}");
    }
}
