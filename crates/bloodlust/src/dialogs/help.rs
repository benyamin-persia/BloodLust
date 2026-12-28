//! The sheet with every shortcut, written from the table that the window acts by.

use bloodlust_art::widgets::{Dialog, below, beside, heading, keycap, line};
use bloodlust_art::{Look, space, type_};
use rune::{El, Tx};

use super::{NAMED, close, pair};
use crate::app::State;
use crate::keys::{Group, SHORTCUTS};

pub(super) fn sheet(look: &Look) -> El {
    let parts = [
        ("Everywhere", Group::Everywhere),
        ("In the list", Group::List),
        ("The window", Group::Window),
    ];
    let parts = parts.map(|(name, group)| {
        let own = SHORTCUTS
            .iter()
            .filter(|own| own.group == group && !own.does.is_empty());
        let lines = own.map(|own| {
            beside(space::GAP)
                .min_h(space::ROOM)
                .child(line(own.does, type_::BODY, look.theme.ink).grow(1.0))
                .child(keycap(look, &own.chord.caps()))
        });
        below(space::SNUG)
            .child(heading(look, name))
            .child(below(space::TIGHT).children(lines))
    });
    let [everywhere, list, window] = parts;
    let (first, rest) = ([everywhere, window], [list]);
    Dialog::new(look, "ask", "Shortcuts")
        .wide()
        .body(
            pair([
            below(space::ROOM)
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(NAMED)
                .children(first),
            below(space::ROOM)
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(NAMED)
                .children(rest),
        ])
        // The keys of one column are not those of the words beside them.
        .gap(space::HALL),
        )
        .el(|state: &mut State, _: &mut Tx| close(state))
}
