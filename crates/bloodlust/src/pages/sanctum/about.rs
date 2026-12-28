//! What this program is, whether there is a newer one, and whose work is in it.

use bloodlust_art::widgets::{Button, below, beside, section, uncut, words};
use bloodlust_art::{Look, Sign, space, type_};
use bloodlust_link::protocol::{Msg, Update, UpdateState};
use rune::{El, Tx};

use crate::app::State;
use crate::dialogs::Ask;
use crate::keys::{Command, caps};

const HOME: &str = "https://github.com/yappologistic/BloodLust";
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(super) fn view(state: &State, look: &Look) -> Vec<El> {
    let theme = &look.theme;
    let about = "A download manager for Linux, Windows and macOS. It is free software under the \
                 GNU General Public License, version 3.";
    let name = beside(space::SNUG)
        .child(uncut("BloodLust", type_::TITLE, theme.title))
        .child(uncut(VERSION, type_::NAME, theme.ink_soft));
    let link = |key: &str, words: &str, sign| {
        Button::quiet(look, format!("sanctum/{key}"), words).with(sign)
    };
    let more = beside(space::SNUG)
        .flex_wrap()
        .child(
            link("home", "Source and help", Sign::Open)
                .on_press(|state: &mut State, tx: &mut Tx| state.browse(HOME, tx)),
        )
        .child(
            link("keys", "Shortcuts", Sign::Keys)
                .keys(caps(Command::Help))
                .on_press(|state: &mut State| state.ask = Some(Ask::Help)),
        )
        .child(
            link("licences", "Licences", Sign::Scroll)
                .on_press(|state: &mut State| state.ask = Some(Ask::Licences)),
        );
    vec![
        section(look, "BloodLust", None),
        below(space::SNUG).py(space::GAP).child(name).child(words(
            about,
            type_::BODY,
            theme.ink_soft,
        )),
        more,
        section(look, "Version", None),
        update(look, &state.core.update),
    ]
}

fn update(look: &Look, update: &Update) -> El {
    let theme = &look.theme;
    let told = match update.state {
        UpdateState::Unknown => "Not checked for new versions yet.".to_owned(),
        UpdateState::Checking => "Checking for new versions.".to_owned(),
        UpdateState::Newest => "This is the newest version.".to_owned(),
        UpdateState::Available => format!("Version {} is out.", update.version),
        UpdateState::Failed => format!("The check failed. {}", update.problem),
    };
    let new = update.state == UpdateState::Available;
    let action = if new {
        let page = update.page.clone();
        Button::main(look, "sanctum/get", "Get it")
            .on_press(move |state: &mut State, tx: &mut Tx| state.browse(&page, tx))
    } else {
        Button::second(look, "sanctum/check", "Check now")
            .busy(update.state == UpdateState::Checking)
            .on_press(|state: &mut State| state.send(Msg::CheckUpdate))
    };
    let notes = (new && !update.notes.is_empty())
        .then(|| words(&*update.notes, type_::SECOND, theme.ink_soft));
    let told = words(told, type_::BODY, theme.ink).grow(1.0).min_w(0.0);
    below(space::SNUG)
        .py(space::SNUG)
        .child(beside(space::WIDE).w_full().child(told).child(action))
        .children(notes)
}
