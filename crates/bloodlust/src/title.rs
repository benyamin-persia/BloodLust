//! The beam at the top of the window, in place of the system's own bar: it carries the name and
//! moves the window, and the system's buttons lie in one of its ends.

use bloodlust_art::{Breadth, FOOT, Look, SIDE, TOP};
use rune::{Cx, El, Titlebar};

use crate::app::State;

/// What the window asks the system for, on every one of them.
pub(crate) fn titlebar() -> Titlebar {
    Titlebar::new(TOP).own_frame(true)
}

/// Whether the iron goes all the way round. A window that fills the screen has no edge to frame,
/// and a narrow one has no room for it: they have the beam alone.
pub(crate) fn framed(look: &Look, maximized: bool) -> bool {
    !maximized && look.breadth() != Breadth::Narrow
}

/// What the iron takes at the sides and at the foot.
pub(crate) fn room(framed: bool) -> [f32; 2] {
    if framed { [SIDE, FOOT] } else { [0.0, 0.0] }
}

/// The part of the beam that is taken hold of. The iron itself is drawn over the whole window.
pub(crate) fn handle(look: &Look, cx: &mut Cx<State>, zoom: f32) -> El {
    cx.titlebar_height(TOP * zoom);
    cx.caption_color(look.theme.ink_soft);
    rune::row()
        .key("title")
        .w_full()
        .h(TOP)
        .shrink_by(0.0)
        .window_drag()
}
