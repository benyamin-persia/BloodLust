//! Taking downloads to another place: between two others in the order of starting, to a category,
//! or to the queues.

use std::collections::HashSet;

use bloodlust_art::widgets::{self, line};
use bloodlust_art::{Edge, Look, Plate, space, type_};
use bloodlust_link::protocol::{Id, Msg};
use rune::{DragPayload, El, PayloadHover, Tx};

use crate::app::{Menu, State};
use crate::figures;
use crate::menu::About;

/// What is on its way.
struct Taken(Vec<Id>);

/// What the pointer is over with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Over {
    /// It would go in front of this one, or behind it.
    Row {
        id: Id,
        behind: bool,
    },
    Category(Id),
    Queues,
}

/// The place of the queues in the rail.
pub(crate) const QUEUES: &str = "rail/covens";

/// How a list goes on: its next one is below or beside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    Down,
    Right,
}

/// A download that can be taken.
pub(crate) fn source(el: El, id: Id) -> El {
    el.draggable(move |state: &State| Some(DragPayload::new(Taken(state.taken(id)))))
        .drag_preview(move |state: &State| preview(state, id))
}

/// One that others can be put beside. It is `long` in the `way` that the list goes on.
pub(crate) fn beside(el: El, state: &State, look: &Look, id: Id, way: Way, long: f32) -> El {
    if !state.list.is_in_order() {
        return el;
    }
    let half = long * 0.5;
    let here = match state.over {
        Some(Over::Row { id: own, behind }) if own == id => Some(edge(look, way, behind)),
        _ => None,
    };
    el.children(here)
        .on_payload_hover(move |state: &mut State, hover: &PayloadHover, _: &mut Tx| {
            let behind = hover.point().is_some_and(|point| match way {
                Way::Down => point.y > half,
                Way::Right => point.x > half,
            });
            state.hold_over(hover, Over::Row { id, behind });
        })
        .on_payload_drop_as(move |state: &mut State, taken: &Taken, _, _: &mut Tx| {
            if let Some(Over::Row { behind, .. }) = state.over {
                state.put_beside(&taken.0, id, behind);
            }
        })
}

/// Something else that takes what is dropped on it, and is lit while something is over it.
pub(crate) fn target(el: El, state: &State, look: &Look, own: Over) -> El {
    let lit = state.over == Some(own);
    let el = if lit { el.child(seam(look)) } else { el };
    el.on_payload_hover(move |state: &mut State, hover: &PayloadHover, _: &mut Tx| {
        state.hold_over(hover, own);
    })
    .on_payload_drop_as(move |state: &mut State, taken: &Taken, _, tx: &mut Tx| {
        let ids = state.living(&taken.0);
        if ids.is_empty() {
            return;
        }
        match own {
            Over::Category(id) => state.send(Msg::SetCategory {
                ids,
                category: Some(id),
            }),
            Over::Queues => state.ask_for_queue(&ids, tx),
            Over::Row { .. } => {}
        }
    })
}

/// The edge between two rows, where it would go.
fn edge(look: &Look, way: Way, behind: bool) -> El {
    let (start, end) = if behind {
        (None, Some(-1.0))
    } else {
        (Some(-1.0), None)
    };
    let zero = Some(0.0);
    let line = match way {
        Way::Down => rune::el().pin(zero, start, zero, end).h(2.0),
        Way::Right => rune::el().pin(start, zero, end, zero).w(2.0),
    };
    line.fill(look.theme.blood_bright).inert()
}

/// The light around what takes it.
fn seam(look: &Look) -> El {
    let theme = &look.theme;
    let zero = Some(0.0);
    let light = rune::el().pin(zero, zero, zero, zero).inert();
    Plate::new(
        Edge::Cut(3.0),
        theme.blood_bright.alpha(0.2),
        theme.blood_bright,
    )
    .under(look, light)
}

/// The name of the one, or how many there are, under the pointer.
fn preview(state: &State, id: Id) -> El {
    let look = &*state.look();
    let theme = &look.theme;
    let many = state.taken(id).len();
    let name = state.core.downloads.get(&id).map(|own| &*own.name);
    let words = match name {
        Some(name) if many == 1 => name.to_owned(),
        _ => figures::count(many, "download", "downloads"),
    };
    let ground = widgets::beside(0.0)
        .h(space::LINE)
        .px(space::GAP)
        .max_w(PREVIEW)
        .drop_shadow(0.0, 6.0, 16.0, theme.shadow);
    Plate::new(Edge::Cut(5.0), theme.ledge, theme.silver())
        .under(look, ground)
        .child(line(words, type_::LABEL, theme.title))
}

const PREVIEW: f32 = 280.0;

impl State {
    /// Whoever takes one of those that are chosen takes them all.
    fn taken(&self, id: Id) -> Vec<Id> {
        if self.selection.has(id) {
            self.chosen()
        } else {
            vec![id]
        }
    }

    /// Those of them that are still there. One can go while it is held.
    fn living(&self, ids: &[Id]) -> Vec<Id> {
        let own = |id: &Id| self.core.downloads.contains_key(id);
        ids.iter().copied().filter(own).collect()
    }

    fn hold_over(&mut self, hover: &PayloadHover, over: Over) {
        self.over = (!hover.left()).then_some(over);
    }

    /// Puts them in front of another one in the order of starting, or behind it. Among themselves
    /// they stay as they are, whatever the list is sorted by.
    pub(crate) fn put_beside(&self, ids: &[Id], other: Id, behind: bool) {
        let ids: HashSet<Id> = ids.iter().copied().collect();
        let (ids, rest): (Vec<Id>, Vec<Id>) =
            self.core.order.iter().partition(|id| ids.contains(id));
        if ids.is_empty() || !rest.contains(&other) {
            return;
        }
        let before = if behind {
            let mut rest = rest.into_iter().skip_while(|id| *id != other);
            rest.nth(1)
        } else {
            Some(other)
        };
        self.send(Msg::Reorder { ids, before });
    }

    /// There can be many queues, so they are in a menu beside the place where it was dropped.
    fn ask_for_queue(&mut self, ids: &[Id], tx: &mut Tx) {
        // They are the chosen ones, or a single one that was not.
        if let [id] = ids {
            self.selection.only(*id);
            self.watch();
        }
        let ids = ids.to_vec();
        tx.read_layout(QUEUES, move |state: &mut Self, place, _| {
            if let Some([x, y, wide, _]) = place {
                let about = About::new(state, ids, [x + wide, y]);
                state.menu = Some(Menu::RowsQueue(about));
            }
        });
    }
}
