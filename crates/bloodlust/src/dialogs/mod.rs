//! What stands over the page and wants an answer. There is one at a time.

pub(crate) mod category;
pub(crate) mod countdown;
pub(crate) mod edit;
mod help;
mod licences;
pub(crate) mod offer;
mod question;
pub(crate) mod site;

use bloodlust_art::widgets::{below, uncut};
use bloodlust_art::{Look, space, type_};
use bloodlust_link::protocol::Id;
use rune::El;

use crate::app::State;
use edit::Edit;

/// The most that the core opens for one file.
const MOST_CONNECTIONS: u32 = 32;

/// What the window asks or shows.
#[derive(Debug)]
pub(crate) enum Ask {
    RemoveFiles(Vec<Id>),
    RemoveQueue(Id),
    RemoveCategory(Id),
    RemoveSite(Id),
    ResetCategories,
    /// Whether to end the program although something runs. If not, what was open before is there
    /// again.
    Quit(Option<Box<Ask>>),
    Edit(Box<Edit>),
    Category(Box<category::Draft>),
    Site(Box<site::Draft>),
    Licences,
    Help,
}

impl Ask {
    /// Without these downloads. `None` when it is about nothing any more.
    pub(crate) fn without(self, gone: &[Id]) -> Option<Self> {
        match self {
            Self::RemoveFiles(mut ids) => {
                ids.retain(|id| !gone.contains(id));
                (!ids.is_empty()).then_some(Self::RemoveFiles(ids))
            }
            Self::Edit(edit) if gone.contains(&edit.id()) => None,
            Self::Quit(before) => {
                let before = before.and_then(|before| before.without(gone));
                Some(Self::Quit(before.map(Box::new)))
            }
            other => Some(other),
        }
    }
}

pub(crate) fn ask(state: &State, look: &Look) -> Option<El> {
    Some(match state.ask.as_ref()? {
        Ask::RemoveFiles(ids) => question::remove_files(state, look, ids),
        Ask::RemoveQueue(id) => question::remove_queue(state, look, *id),
        Ask::RemoveCategory(id) => question::remove_category(state, look, *id),
        Ask::RemoveSite(id) => question::remove_site(state, look, *id),
        Ask::ResetCategories => question::reset_categories(look),
        Ask::Quit(_) => question::quit(state, look),
        Ask::Edit(edit) => edit::dialog(state, look, edit),
        Ask::Category(draft) => category::dialog(look, draft),
        Ask::Site(draft) => site::dialog(state, look, draft),
        Ask::Licences => licences::dialog(look),
        Ask::Help => help::sheet(look),
    })
}

fn close(state: &mut State) {
    state.ask = match state.ask.take() {
        Some(Ask::Quit(before)) => before.map(|before| *before),
        _ => None,
    };
    state.menu = None;
}

/// Two controls stand beside each other where there is room for both.
const NAMED: f32 = 240.0;

/// A field or a choice with its name over it.
fn named(look: &Look, name: &str, control: El) -> El {
    below(space::TIGHT)
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(NAMED)
        .child(uncut(name, type_::SECOND, look.theme.ink_soft))
        .child(control)
}

fn pair(children: impl IntoIterator<Item = El>) -> El {
    rune::row()
        .w_full()
        .flex_wrap()
        .gap(space::GAP)
        .children(children)
}
