//! What happens in a minute because everything is done, and the way to stop it.

use bloodlust_art::widgets::{Button, Dialog, below, beside, words};
use bloodlust_art::{Look, space, type_, watch};
use bloodlust_link::protocol::{After, Msg};
use rune::{Cx, El, Tx};

use crate::app::State;
use crate::figures;
use crate::list::Filter;

/// How high the watch is.
const WATCH: f32 = 152.0;

/// The seconds that are left at `now`, and when there is one less. It never says none.
fn left(at: i64, now: i64) -> (i64, i64) {
    let left = (at - now).max(1);
    let seconds = (left + 999) / 1000;
    (seconds, at - (seconds - 1) * 1000)
}

pub(crate) fn dialog(state: &State, look: &Look, cx: &Cx<State>) -> Option<El> {
    let own = state.core.countdown.as_ref()?;
    let (what, cancel) = match own.after {
        After::Nothing => return None,
        After::Quit => ("Quitting", "Cancel quit"),
        After::Sleep => ("Going to sleep", "Cancel sleep"),
        After::ShutDown => ("Shutting down", "Cancel shutdown"),
    };
    let (seconds, next) = left(own.at, cx.unix_ms());
    cx.wake_at_unix(next);
    let theme = &look.theme;
    let seconds = usize::try_from(seconds).unwrap_or_default();
    let when = figures::count(seconds, "second", "seconds");
    let counts = state.list.total();
    let open = counts.of(Filter::All) - counts.of(Filter::Finished);
    let open = (open > 0).then(|| {
        let many = figures::count(open, "download is", "downloads are");
        let text = format!("{many} not finished. What is there is kept.");
        words(text, type_::SECOND, theme.ink_soft)
    });
    #[expect(clippy::cast_precision_loss, reason = "a minute")]
    state.hand.set(seconds as f32 / 60.0);
    let told = below(space::GAP)
        .grow(1.0)
        .min_w(0.0)
        .child(words(&*own.reason, type_::BODY, theme.ink))
        .children(open);
    let body = beside(space::ROOM)
        .child(watch(look, "countdown/watch", &state.hand, WATCH))
        .child(told);
    let stop = |state: &mut State, _: &mut Tx| state.send(Msg::CancelAfter);
    let stay = Button::main(look, "countdown/stay", cancel)
        .on_press(stop)
        .autofocus();
    let now = Button::quiet(look, "countdown/now", "Now")
        .on_press(|state: &mut State| state.send(Msg::AfterNow));
    let dialog = Dialog::new(look, "countdown", format!("{what} in {when}"))
        .body(body)
        .foot([now, stay])
        .el(stop);
    Some(dialog)
}

#[cfg(test)]
mod tests {
    use super::left;

    #[test]
    fn it_counts_whole_seconds_and_wakes_when_one_is_over() {
        assert_eq!(left(60_000, 0), (60, 1_000));
        assert_eq!(left(60_000, 1), (60, 1_000));
        assert_eq!(left(60_000, 1_000), (59, 2_000));
        assert_eq!(left(60_000, 59_999), (1, 60_000));
        // The core is a little late.
        assert_eq!(left(60_000, 60_500).0, 1);
    }
}
