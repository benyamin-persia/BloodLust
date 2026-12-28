//! The list as a grid of cells, for whoever looks for things and not for lines.

use std::rc::Rc;

use bloodlust_art::widgets::{beside, chosen, line, uncut, words};
use bloodlust_art::{Lancet, lancet, sign, space, type_};
use bloodlust_link::protocol::{Download, Id};
use rune::El;

use super::blades::{action, answers, sign_of, state_of};
use super::one_list;
use super::wall::{self, Size};
use crate::app::State;
use crate::drag::{self, Way};
use crate::list::is_measured;
use crate::words::status;

/// The least width of a cell, and its height.
pub(super) const CELL: Size = Size {
    least: 256.0,
    high: GLASS + 2.0 * space::GAP,
};
/// How high the window in a cell is.
const GLASS: f32 = 168.0;
/// What the sign of its category measures.
const OBJECT: f32 = 20.0;

pub(super) fn list(state: &State) -> El {
    let Some(wall) = state.wall() else {
        return rune::el();
    };
    let ids: Rc<[Id]> = state.list.shown().into();
    let keys = Rc::clone(&ids);
    let size = wall.cell();
    let look = state.look();
    let grid = rune::col()
        .w_full()
        .gap(wall::GAP)
        .role("listbox")
        .label("Downloads")
        .growth(look.motion.rows())
        .virtual_grid(
            ids.len(),
            size,
            move |_: &State, at| {
                let id = keys.get(at);
                id.map_or_else(String::new, |id| format!("row/{id}")).into()
            },
            move |state: &State, at| {
                let download = ids.get(at).and_then(|id| state.core.downloads.get(id));
                download.map_or_else(rune::el, |download| cell(state, download, size))
            },
        );
    let all = rune::col().w_full().py(space::SNUG).child(grid);
    one_list(state, &look, "hunt/grid", all).scroll_edge_fade(space::ROOM)
}

fn cell(state: &State, download: &Download, size: (f32, f32)) -> El {
    let look = &*state.look();
    let theme = &look.theme;
    let id = download.id;
    let own = state.moves.of(download, state.units());
    let on = state.selection.has(id);
    let told = status(download);
    let glass = lancet(
        look,
        &format!("blade/{id}"),
        &format!("{}: {told}", download.name),
        Lancet {
            state: state_of(download.status),
            share: &own.share,
            measured: is_measured(download),
            seed: id,
        },
        GLASS,
    );
    let share = uncut("", type_::NUMBER, theme.ink)
        .live_text_reflow(&own.percent)
        .a11y_hidden();
    let head = beside(space::TIGHT)
        .w_full()
        .min_h(space::HILT / 2.0)
        .child(share)
        .child(rune::el().grow(1.0))
        .children(action(look, download));
    let name = words(&*download.name, type_::NAME, theme.title)
        .max_lines(3)
        .help_when_truncated(&*download.name);
    let about = match &download.fault {
        Some(fault) => line(&*fault.title, type_::SECOND, theme.wound),
        None => line(told, type_::SECOND, theme.ink_soft),
    };
    let speed = uncut("", type_::SECOND, theme.ink_soft).live_text_reflow(&own.speed);
    let foot = rune::col()
        .a11y_hidden()
        .w_full()
        .gap(space::TIGHT)
        .child(sign(sign_of(state, download), OBJECT, theme.ink_faint))
        .child(about)
        .child(speed);
    let texts = rune::col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .child(head)
        .child(name)
        .child(rune::el().grow(1.0))
        .child(foot);
    let ground = rune::row()
        .w(size.0)
        .h(size.1)
        .padding(space::GAP)
        .gap(space::WIDE);
    let cell = chosen(look, ground, on).child(glass).child(texts);
    let cell = answers(cell, state, download, told);
    look.motion
        .cell(drag::beside(cell, state, look, id, Way::Right, size.0))
}
