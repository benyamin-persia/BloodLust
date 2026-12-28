//! What stands in the window when the core is gone and nothing else would work.

use bloodlust_art::widgets::{Button, beside, scrolling, words};
use bloodlust_art::{Look, cracked_heart, space, type_};
use rune::{Align, El, Tx};

use crate::app::State;
use crate::bridge::Dead;

/// How wide the words are, and how many lines of its last ones are shown. All are in the report.
const WIDE: f32 = 460.0;
const LINES: usize = 4;
const PICTURE: f32 = 200.0;
/// Lower windows have room for the words only.
const LOW: f32 = 560.0;

pub(crate) fn view(look: &Look, dead: &Dead) -> El {
    let theme = &look.theme;
    let said = |text: &str, font, color| words(text, font, color).align(Align::Center).max_w(WIDE);
    let last = dead.detail.trim();
    let detail = (!last.is_empty()).then(|| {
        said(last, type_::SECOND, theme.ink_faint)
            .max_lines(LINES)
            .help_when_truncated(last)
    });
    let report = format!(
        "BloodLust {} on {}\n{}\n{}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        dead.message,
        dead.detail
    );
    let copy = Button::quiet(look, "stopped/copy", "Copy report")
        .on_press(move |_: &mut State, tx: &mut Tx| tx.copy(report.clone()));
    let quit = Button::plain(look, "stopped/quit", "Quit")
        .on_press(|_: &mut State, tx: &mut Tx| tx.quit());
    let again = Button::main(look, "stopped/again", "Start again")
        .on_press(State::restart)
        .autofocus();
    let buttons = beside(space::GAP)
        .flex_wrap()
        .justify_center()
        .children([copy, quit, again]);
    let title = said("The heart has stopped", type_::TITLE, theme.title)
        .role("heading")
        .level(1);
    let hint = "Your downloads are safe. They go on from where they were last saved.";
    let all = rune::col()
        .w_full()
        .center()
        .gap(space::GAP)
        .padding(space::ROOM)
        .children((look.height >= LOW).then(|| cracked_heart(look, PICTURE)))
        .child(title)
        .child(said(&dead.message, type_::BODY, theme.ink))
        .child(said(hint, type_::BODY, theme.ink_soft))
        .children(detail)
        .child(buttons.mt(space::GAP));
    // In the middle while there is room, and scrolled when there is none.
    let all = scrolling(all).min_h(0.0).shrink();
    rune::col()
        .key("stopped")
        .grow(1.0)
        .h_full()
        .justify_center()
        .child(all)
}
