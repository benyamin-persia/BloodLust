//! A keyring that lets the person wait.

use rune::{QuitReason, QuitResponse};

use super::hands::Hands;
use super::nothing_runs;
use crate::bridge::{Dead, Incoming};

const SIZE: (f32, f32) = (1280.0, 800.0);
const NOTICE: &str = "toast/keyring";

/// Nothing runs, so that nobody is asked before the window closes.
fn hands() -> Hands {
    let mut hands = Hands::on("hunt", SIZE);
    hands.0.update(|state, _| nothing_runs(state));
    hands.pass();
    hands
}

fn hear(hands: &Hands, incoming: Incoming) {
    hands.0.state.bridge.as_ref().unwrap().say(incoming);
}

/// Goes on for this many tenths of a second. Whether the notice was there in one of them.
fn shows(hands: &mut Hands, tenths: usize) -> bool {
    let mut seen = false;
    for _ in 0..tenths {
        hands.0.frame(0.1);
        seen |= hands.has(NOTICE);
    }
    seen
}

#[test]
fn an_answer_at_once_never_shows_a_notice() {
    let mut hands = hands();
    hear(&hands, Incoming::Asked(1));
    hear(&hands, Incoming::Answered(1));
    assert!(!shows(&mut hands, 30));
    // And one that takes a moment.
    hear(&hands, Incoming::Asked(2));
    assert!(!shows(&mut hands, 8));
    hear(&hands, Incoming::Answered(2));
    assert!(!shows(&mut hands, 30));
}

#[test]
fn a_late_answer_takes_the_notice_away() {
    let mut hands = hands();
    hear(&hands, Incoming::Asked(1));
    assert!(!shows(&mut hands, 8));
    shows(&mut hands, 5);
    // It stays, however long the person takes.
    for _ in 0..200 {
        assert!(shows(&mut hands, 1));
    }
    hear(&hands, Incoming::Answered(1));
    shows(&mut hands, 1);
    assert!(!shows(&mut hands, 30));
}

#[test]
fn a_person_can_quit_while_the_question_is_open() {
    let mut hands = hands();
    hear(&hands, Incoming::Asked(1));
    shows(&mut hands, 15);
    assert!(hands.has(NOTICE));
    let mut answer = QuitResponse::Defer;
    let given = &mut answer;
    hands
        .0
        .update(|state, tx| *given = state.may_quit(QuitReason::User, tx));
    assert_eq!(answer, QuitResponse::Quit);
}

/// The next core asks again by itself, and the old one does not hear an answer any more.
#[test]
fn a_question_goes_with_the_core_that_put_it() {
    let mut hands = hands();
    hear(&hands, Incoming::Asked(1));
    shows(&mut hands, 15);
    hear(
        &hands,
        Incoming::Died(Dead {
            message: String::new(),
            detail: String::new(),
        }),
    );
    shows(&mut hands, 1);
    hands.0.update(|state, _| state.restart());
    assert!(!shows(&mut hands, 30));
}
