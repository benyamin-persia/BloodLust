//! What the program does on the desktop.

use bloodlust_art::Look;
use bloodlust_art::widgets::{section, setting, switch};
use rune::{El, Tx};

use super::control::turned;
use crate::app::State;

pub(super) fn view(state: &State, look: &Look) -> Vec<El> {
    let tray = [
        "Stay in the tray",
        "Closing the window leaves the downloads running.",
    ];
    let start = ["Start with the system", "In the tray, without a window."];
    let awake = ["Keep the computer awake", "Only while something runs."];
    let copied = [
        "Watch for copied links",
        "Copying a link to a file opens the window.",
    ];
    let update = [
        "Check for new versions",
        "Nothing is ever installed by itself.",
    ];
    let away = "Only while you are not in this window.";
    let finished = ["When a download is finished", away];
    let failed = ["When a download failed", away];
    vec![
        section(look, "Application", None),
        turned(state, look, "tray", tray, |settings| {
            &mut settings.system.tray
        }),
        turned(state, look, "start", start, |settings| {
            &mut settings.system.start_with_system
        }),
        turned(state, look, "awake", awake, |settings| {
            &mut settings.system.keep_awake
        }),
        turned(state, look, "copied", copied, |settings| {
            &mut settings.system.watch_clipboard
        }),
        turned(state, look, "update", update, |settings| {
            &mut settings.system.check_updates
        }),
        familiar(state, look),
        section(look, "Notifications", None),
        turned(state, look, "finished", finished, |settings| {
            &mut settings.system.notify_finished
        }),
        turned(state, look, "failed", failed, |settings| {
            &mut settings.system.notify_failed
        }),
    ]
}

/// It is no setting: it is there, or it is not.
fn familiar(state: &State, look: &Look) -> El {
    let name = "Small window";
    let hint =
        "The heart and the speed over all other windows. It takes links that you drop on it.";
    let control = switch(look, "sanctum/familiar", name, state.familiar.is_there())
        .on_press(|state: &mut State, tx: &mut Tx| state.turn_familiar(tx));
    setting(look, name, hint, control)
}
