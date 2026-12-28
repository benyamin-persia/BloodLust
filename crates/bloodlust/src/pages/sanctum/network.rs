//! The way to servers.

use bloodlust_art::Look;
use bloodlust_art::widgets::section;
use bloodlust_link::protocol::ProxyMode;
use rune::El;

use super::control::{counted, filled, long, one_of, turned};
use super::written::{What, field};
use crate::app::State;

const MODES: &[(ProxyMode, &str)] = &[
    (ProxyMode::None, "None"),
    (ProxyMode::System, "System"),
    (ProxyMode::Manual, "Custom"),
];

pub(super) fn view(state: &State, look: &Look) -> Vec<El> {
    let patience = [
        "Seconds without an answer",
        "Then the connection is dropped and opened again.",
    ];
    let trust = [
        "Trust every certificate",
        "Anyone in between could then read and change what you download.",
    ];
    let mode = ["Proxy", "System uses the settings of your computer."];
    let of = |what: What, hint| filled(look, what.label(), hint, field(state, look, what));
    let whole = |what: What| long(look, what.label(), field(state, look, what));
    let mut all = vec![
        section(look, "Servers", None),
        counted(state, look, "patience", patience, [5, 600], |settings| {
            &mut settings.network.patience
        }),
        of(
            What::UserAgent,
            "Some servers only answer browsers they know.",
        ),
        turned(state, look, "trust", trust, |settings| {
            &mut settings.network.trust_all
        }),
        section(look, "Proxy", None),
        one_of(state, look, "proxy", mode, MODES, |settings| {
            &mut settings.network.proxy.mode
        }),
    ];
    if state.setting(|settings| settings.network.proxy.mode) == Some(ProxyMode::Manual) {
        all.extend([
            whole(What::ProxyAddress),
            of(What::ProxyUser, ""),
            of(What::ProxyPassword, ""),
            whole(What::ProxyExcept),
        ]);
    }
    all
}
