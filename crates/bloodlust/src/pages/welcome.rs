//! The first start: what this is, where files go and how it looks. One press and it is gone.

use bloodlust_art::widgets::{Button, scrolling, shrine, words};
use bloodlust_art::{Breadth, Look, space, type_};
use rune::{Align, El};

use super::sanctum::{folder, themes};
use crate::app::State;
use crate::window;

/// How wide the words and the choices are.
const WORDS: f32 = 480.0;
const WIDE: f32 = 700.0;

pub(crate) fn view(state: &State, look: &Look) -> El {
    let ground = rune::col()
        .key("welcome")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .justify_center();
    // They come a moment after the window, and nothing may jump then.
    if state.core.settings.is_none() {
        return ground;
    }
    let theme = &look.theme;
    let said = |text, font, color| words(text, font, color).align(Align::Center).max_w(WORDS);
    let title = said("The night is yours", type_::DISPLAY, theme.title)
        .role("heading")
        .level(1);
    let hint = "BloodLust downloads files in many pieces at once and picks up where it left off. \
                Paste a link, drop one on the window, or send it from your browser.";
    let question = |text| {
        words(text, type_::LABEL, theme.ink)
            .align(Align::Center)
            .pt(space::GAP)
    };
    let begin = Button::main(look, "welcome/begin", "Begin the hunt")
        .on_press(State::begin)
        .autofocus();
    let inside = rune::col()
        .w_full()
        .max_w(WIDE)
        .items_center()
        .gap(space::GAP)
        .padding(if look.breadth() == Breadth::Narrow {
            space::ROOM
        } else {
            space::HILT
        })
        .child(title)
        .child(said(hint, type_::BODY, theme.ink_soft))
        .child(question("Where should files go?"))
        .child(folder(state, look))
        .child(question("How should it look?"))
        .child(themes(state, look).w_full().justify_center())
        .child(begin.mt(space::WIDE));
    let all = rune::col()
        .w_full()
        .items_center()
        .padding(space::GAP)
        .child(shrine(look, inside));
    // In the middle while there is room, and scrolled when there is none.
    ground.child(scrolling(all).shrink())
}

impl State {
    /// The first start is over.
    pub(crate) fn begin(&mut self) {
        self.new = false;
        window::met();
    }
}
