//! The Sanctum: every setting. Its parts are plates of iron at the side, and what is changed holds
//! at once.

mod about;
mod browser;
mod control;
mod downloads;
mod looks;
mod network;
mod system;
mod written;
mod yours;

use bloodlust_art::widgets::{Button, Segment, below, page_head, scrolling, segments, side_tabs};
use bloodlust_art::{Breadth, Look, Sign, space};
use bloodlust_link::protocol::{Msg, SettingsPart};
use rune::{El, TextEdit, Tx};

use crate::app::{Page, State};
use crate::words;
pub(crate) use control::Choice;
pub(super) use downloads::folder;
pub(super) use looks::themes;
use written::What;
pub(crate) use written::listed;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Part {
    #[default]
    Look,
    Downloads,
    Network,
    Browser,
    System,
    Categories,
    Sites,
    About,
}

/// What the page keeps while it is open.
#[derive(Debug, Default)]
pub(crate) struct Sanctum {
    pub(crate) part: Part,
    /// The field that is written in now. What the others show is what holds.
    written: Option<(What, TextEdit)>,
}

const PARTS: [(Part, Sign, &str); 8] = [
    (Part::Look, Sign::Paint, "Look"),
    (Part::Downloads, Sign::Download, "Downloads"),
    (Part::Network, Sign::Wire, "Network"),
    (Part::Browser, Sign::Globe, "Browser"),
    (Part::System, Sign::Power, "System"),
    (Part::Categories, Sign::Folder, "Categories"),
    (Part::Sites, Sign::Shield, "Sites"),
    (Part::About, Sign::Info, "About"),
];

/// How wide the plates at the side are.
const SIDE: f32 = 168.0;

pub(crate) fn view(state: &State, look: &Look) -> El {
    let part = state.sanctum.part;
    let [name, plain] = words::place(Page::Sanctum, state.plain());
    let own = match part {
        Part::Look => Some(SettingsPart::Look),
        Part::Downloads => Some(SettingsPart::Downloads),
        Part::Network => Some(SettingsPart::Network),
        Part::Browser => Some(SettingsPart::Browser),
        Part::System => Some(SettingsPart::System),
        Part::Categories | Part::Sites | Part::About => None,
    };
    let back = own.map(|part| {
        Button::quiet(look, "sanctum/back", "Back to defaults")
            .on_press(move |state: &mut State| state.send(Msg::ResetSettings { part }))
    });
    let inside = match part {
        Part::Look => looks::view(state, look),
        Part::Downloads => downloads::view(state, look),
        Part::Network => network::view(state, look),
        Part::Browser => browser::view(state, look),
        Part::System => system::view(state, look),
        Part::Categories => yours::categories(state, look),
        Part::Sites => yours::sites(state, look),
        Part::About => about::view(state, look),
    };
    let inside = below(space::TIGHT)
        .w_full()
        .max_w(space::COLUMN)
        .pb(space::HALL)
        .children(inside);
    let narrow = look.breadth() == Breadth::Narrow;
    let slim = look.breadth() != Breadth::Wide;
    // The room at the left scrolls along, or the light of a chosen theme ends there in a line. In a
    // narrow window it is the margin of the page.
    let (room, out) = if narrow {
        (space::GAP, -space::GAP)
    } else {
        (space::ROOM, 0.0)
    };
    let inside = look.motion.page(scrolling(
        rune::col()
            .key(format!("sanctum/part/{part:?}"))
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .ml(out)
            .pl(room)
            .child(inside),
    ));
    let items = PARTS.map(|(_, sign, words)| Segment {
        sign: Some(sign),
        words,
        bare: slim,
    });
    let at = PARTS.iter().position(|(one, ..)| *one == part);
    let at = at.unwrap_or_default();
    let choose = |state: &mut State, at: usize, _: &mut Tx| {
        if let Some((part, ..)) = PARTS.get(at) {
            state.sanctum.part = *part;
        }
    };
    let label = "Parts of the settings";
    let body = if narrow {
        let parts = segments(look, "sanctum/parts", label, &items, at, choose);
        below(space::GAP).child(parts.w_full()).child(inside)
    } else {
        let side = side_tabs(look, "sanctum/parts", label, &items, at, choose);
        let side = if slim { side } else { side.w(SIDE) };
        rune::row().child(side.shrink_by(0.0)).child(inside)
    };
    super::page(look)
        .gap(space::WIDE)
        .child(page_head(look, name, plain, back))
        .child(body.w_full().grow(1.0).min_h(0.0))
}
