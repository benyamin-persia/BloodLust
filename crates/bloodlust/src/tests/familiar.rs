//! The small window over all others.

use bloodlust_link::protocol::{Msg, Offer, Via};
use rune::{App, AppSpec, Env};

use super::hands::Hands;
use super::settle;
use crate::app::State;
use crate::bridge::Bridge;
use crate::{familiar, scenes};

pub(super) fn familiar_with(scene: &str) -> Hands {
    let app = App::new(AppSpec::<State> {
        fonts: &bloodlust_art::type_::FONTS,
        families: bloodlust_art::type_::FAMILIES,
        poll: Some(State::poll_at),
        ..AppSpec::new("", familiar::SIZE, State::new, familiar::view)
    });
    let mut window = app.headless_runtime(familiar::SIZE, Env::new(true, 1.0));
    window.update(|state, _| {
        (scenes::named(scene).1)(state);
        state.bridge = Some(Bridge::off());
    });
    settle(&mut window);
    Hands(window)
}

#[test]
fn its_buttons_can_be_pressed() {
    let mut hands = familiar_with("hunt");
    hands.press("familiar/all");
    assert_eq!(hands.sent(), [Msg::PauseAll]);
    for button in ["familiar/window", "familiar/close"] {
        assert!(hands.has(button), "{button}");
    }
    let mut hands = familiar_with("hunt-empty");
    hands.press("familiar/all");
    assert_eq!(hands.sent(), [Msg::ResumeAll]);
}

#[test]
fn a_link_that_is_dropped_on_it_is_offered() {
    let mut hands = familiar_with("hunt");
    let link = "https://a.example.org/moon.iso";
    hands.0.drop_text(link, Some((80.0, 90.0)));
    hands.pass();
    let offer = Offer {
        via: Via::Drop,
        text: link.to_owned(),
        ..Offer::default()
    };
    assert_eq!(hands.sent(), [Msg::Offer(offer)]);
}

#[test]
fn everything_on_it_has_a_name() {
    let window = familiar_with("hunt").0;
    let issues = window.a11y_audit();
    assert!(issues.is_empty(), "{issues:#?}");
}
