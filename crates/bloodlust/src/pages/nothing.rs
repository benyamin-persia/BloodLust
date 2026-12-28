//! What stands where a list would be when there is nothing to show.

use bloodlust_art::widgets::{Button, Picture, empty, scrolling};
use bloodlust_art::{Look, Sign, chalice};
use rune::{El, TextEdit};

use crate::app::State;
use crate::list::{Filter, Query};

/// A picture and words in the middle, which scroll where they have no room.
pub(super) fn nothing(
    look: &Look,
    picture: impl Into<Picture>,
    title: &str,
    hint: &str,
    action: Option<El>,
) -> El {
    let words = empty(look, picture, title, hint, action).shrink_by(0.0);
    rune::col()
        .key("nothing")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .justify_center()
        .child(scrolling(rune::col().w_full().child(words)).shrink())
}

/// How high the cup is, dark before the first download and full after the last.
const CHALICE: f32 = 200.0;

/// Why the list of the Hunt is empty, and what can be done about it.
pub(super) fn in_hunt(state: &State, look: &Look) -> El {
    let counts = state.list.total();
    let all = counts.of(Filter::All);
    let query = &state.query;
    if all == 0 {
        let hint = "Paste a link anywhere, or drop one on the window, and the hunt begins.";
        return nothing(
            look,
            chalice(look, CHALICE, false),
            "The night is young",
            hint,
            None,
        );
    }
    let every = Button::second(look, "nothing/all", "Show all").on_press(State::show_all);
    let because = |own: Picture, title, hint| nothing(look, own, title, hint, Some(every));
    if !query.search.is_empty() {
        let hint = "The search looks at names and links.";
        return because(Sign::Search.into(), "Nothing matches", hint);
    }
    if query.category.is_some() {
        let hint = "No downloads in this category here.";
        return because(Sign::Folder.into(), "Nothing of this kind", hint);
    }
    if matches!(query.filter, Filter::Running | Filter::Waiting)
        && all == counts.of(Filter::Finished)
    {
        let hint = if state.plain() {
            "Everything you asked for has arrived."
        } else {
            "Everything you asked for has arrived. It rests in the Crypt."
        };
        return because(
            chalice(look, CHALICE, true).into(),
            "Everything is finished",
            hint,
        );
    }
    let (title, hint) = match query.filter {
        Filter::Running => (
            "Nothing is running",
            "Resume a download, or wait for its turn.",
        ),
        Filter::Waiting => ("Nothing is waiting", "Every download has had its turn."),
        Filter::Paused => ("Nothing is paused", "Paused downloads show up here."),
        Filter::Failed => (
            "Nothing has failed",
            "If something does, you will see why here.",
        ),
        Filter::All | Filter::Finished => (
            "Nothing is finished yet",
            "Finished downloads show up here.",
        ),
    };
    because(Sign::Hunt.into(), title, hint)
}

impl State {
    /// Takes back all that hides a part of the list.
    pub(crate) fn show_all(&mut self) {
        self.search = TextEdit::new("");
        self.query = Query {
            sort: self.query.sort,
            down: self.query.down,
            ..Query::default()
        };
        self.ask_list();
    }
}
