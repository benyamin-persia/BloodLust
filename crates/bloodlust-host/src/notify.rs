//! Messages outside the window, in the way the system shows them.

use rune_notify::{Click, Identity, Notification};

use crate::system::APP_ID;

/// Gives the program its name for messages, and calls `clicked` with the id of a message that was
/// clicked, on another thread. This belongs at the very start of the program, because a click may
/// be why it was started.
pub fn on_click(clicked: impl Fn(String) + Send + Sync + 'static) {
    // It fails only where the registry cannot be written, and then there are no messages.
    let _ = rune_notify::register(&Identity::new(APP_ID, "BloodLust").icon_name(APP_ID));
    rune_notify::on_click(move |click: Click| clicked(click.id));
    rune_notify::prepare();
}

/// Shows a message, in place of an earlier one with the same id. False when the system shows none.
pub fn post(title: &str, body: &str, id: &str) -> bool {
    rune_notify::post(&Notification::new(id, title).body(body))
}
