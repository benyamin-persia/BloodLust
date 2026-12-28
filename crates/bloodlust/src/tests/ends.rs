//! How the window ends.

use bloodlust_link::protocol::{Event, Msg, Pulse, Status};
use rune::{Key, Mods, QuitReason, QuitResponse};

use super::hands::Hands;
use crate::dialogs::Ask;

const SIZE: (f32, f32) = (1280.0, 800.0);

fn may_quit(hands: &mut Hands, reason: QuitReason) -> QuitResponse {
    let mut answer = QuitResponse::Quit;
    let given = &mut answer;
    hands
        .0
        .update(|state, tx| *given = state.may_quit(reason, tx));
    hands.pass();
    answer
}

#[test]
fn a_person_is_asked_while_something_runs_and_the_system_is_not() {
    let mut hands = Hands::on("hunt", SIZE);
    assert_eq!(may_quit(&mut hands, QuitReason::User), QuitResponse::Defer);
    assert!(matches!(hands.0.state.ask, Some(Ask::Quit(_))));
    let end = may_quit(&mut hands, QuitReason::SessionEnd);
    assert_eq!(end, QuitResponse::Quit);
}

/// The last pulse comes before the word that a download is finished, and still counts it.
#[test]
fn nobody_is_asked_about_what_has_just_finished() {
    let mut hands = Hands::on("hunt", SIZE);
    hands.0.update(|state, _| {
        let mut changed: Vec<_> = state
            .core
            .downloads
            .values()
            .map(|own| (**own).clone())
            .collect();
        for download in &mut changed {
            download.status = Status::Finished;
        }
        let gone = Vec::new();
        state.apply(Event::Pulse(Pulse {
            running: 1,
            ..Pulse::default()
        }));
        state.apply(Event::Downloads { changed, gone });
    });
    assert_eq!(may_quit(&mut hands, QuitReason::User), QuitResponse::Quit);
}

/// Whatever closes the dialog leaves the computer on.
#[test]
fn a_countdown_that_is_closed_is_called_off() {
    for close in ["countdown/stay", "countdown/close", "Esc"] {
        let mut hands = Hands::on("countdown", SIZE);
        if close == "Esc" {
            hands.key(Key::Escape, Mods::NONE);
        } else {
            hands.press(close);
        }
        assert_eq!(hands.sent(), [Msg::CancelAfter], "{close}");
    }
}
