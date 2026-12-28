//! The Crypt: everything that is finished, the newest first and day by day.

use std::rc::Rc;

use bloodlust_art::widgets::{
    Button, below, beside, chosen, heading, line, page_head, uncut, words,
};
use bloodlust_art::{Breadth, Look, Sign, Thing, object, space, type_};
use bloodlust_link::protocol::{Category, Download, Msg};
use rune::{Align, Cx, El, GridSection, GridSectionItem, LocalTime, Tx};

use super::one_list;
use crate::app::{Page, State};
use crate::figures;
use crate::keys::{Command, caps};
use crate::list::Filter;
use crate::menu;
use crate::pages::nothing::nothing;
use crate::pages::wall::{self, Size};
use crate::pages::{blades, detail, hunt, page};
use crate::words as say;

/// The least width of a niche, and its height.
pub(super) const NICHE: Size = Size {
    least: 272.0,
    high: 92.0,
};
/// Around the days and between the niches.
const HEAD: f32 = 44.0;
/// What the object in a niche measures.
const OBJECT: f32 = 52.0;
/// The one that stands for all of them while there are none.
const ALONE: f32 = 112.0;

pub(crate) fn view(state: &State, look: &Look, cx: &Cx<State>) -> El {
    let narrow = look.breadth() == Breadth::Narrow;
    let [name, plain] = say::place(Page::Crypt, state.plain());
    let none = state.list.total().of(Filter::Finished) == 0;
    let clear = (!none).then(|| {
        Button::second(
            look,
            "crypt/clear",
            if narrow { "Clear" } else { "Clear the list" },
        )
        .on_press(|state: &mut State| state.send(Msg::ClearFinished))
    });
    let main = page(look)
        .key("crypt/page")
        .child(page_head(look, name, plain, clear).key("crypt/head"))
        .children((!none).then(|| tools(state, look)))
        .child(content(state, look, cx, none));
    rune::row()
        .w_full()
        .h_full()
        .child(main)
        .children(detail::at_side(state, look))
}

/// How many there are, or what can be done with several, and the search.
fn tools(state: &State, look: &Look) -> El {
    let many = state.list.shown().len();
    let told = uncut(
        figures::count(many, "file", "files"),
        type_::BODY,
        look.theme.ink_soft,
    );
    let told = menu::bar(state, look).unwrap_or(told);
    beside(space::WIDE)
        .key("crypt/tools")
        .w_full()
        .min_h(space::LINE)
        .shrink_by(0.0)
        .child(rune::row().grow(1.0).min_w(0.0).child(told))
        .child(hunt::search(state, look).w(hunt::SEARCH_WIDE).shrink())
}

fn content(state: &State, look: &Look, cx: &Cx<State>, none: bool) -> El {
    if none {
        let hint = "Finished downloads come to rest here.";
        let alone = object(look, Thing::Phial, ALONE);
        return nothing(look, alone, "Nothing rests here yet", hint, None);
    }
    if state.list.shown().is_empty() {
        let hint = "The search looks at names and links.";
        let title = "Nothing matches";
        return nothing(look, Sign::Search, title, hint, None);
    }
    niches(state, look, cx)
}

fn niches(state: &State, look: &Look, cx: &Cx<State>) -> El {
    let now = cx.unix_ms();
    cx.wake_at_unix(figures::next_day(now));
    let Some(wall) = state.wall().map(Rc::new) else {
        return rune::el();
    };
    let sections: Vec<GridSection> = wall
        .days()
        .map(|(_, many)| GridSection::new(many).header_height(HEAD))
        .collect();
    let keys = Rc::clone(&wall);
    let grid = rune::col()
        .key("crypt/wall")
        .w_full()
        .gap(wall::GAP)
        .role("listbox")
        .label("Finished downloads")
        .growth(look.motion.rows())
        .virtual_grid_sections(
            sections,
            wall.cell(),
            move |state: &State, item| {
                let own = |at: usize| state.list.shown().get(at).copied().unwrap_or_default();
                match item {
                    GridSectionItem::Header(section) => {
                        format!("crypt/day/{}", own(keys.first(section))).into()
                    }
                    GridSectionItem::Tile { section, index } => {
                        format!("row/{}", own(keys.first(section) + index)).into()
                    }
                }
            },
            move |state: &State, item| {
                let look = state.look();
                let own = |at: usize| {
                    let id = state.list.shown().get(at)?;
                    state.core.downloads.get(id)
                };
                match item {
                    GridSectionItem::Header(section) => own(wall.first(section))
                        .map_or_else(rune::el, |first| {
                            day(&look, &figures::day(first.finished, now))
                        }),
                    GridSectionItem::Tile { section, index } => own(wall.first(section) + index)
                        .map_or_else(rune::el, |download| {
                            niche(state, &look, download, wall.cell())
                        }),
                }
            },
        );
    let all = rune::col().w_full().pb(space::ROOM).child(grid);
    one_list(state, look, "crypt/list", all).scroll_edge_fade(space::ROOM)
}

fn day(look: &Look, name: &str) -> El {
    rune::col()
        .w_full()
        .h(HEAD)
        .justify_center()
        .child(heading(look, name))
}

/// The large sign of its category.
fn thing_of(state: &State, download: &Download) -> Thing {
    let own = |category: &&Category| Some(category.id) == download.category;
    let category = state.core.categories.iter().find(own);
    match category.map_or("", |category| &category.sign) {
        "film" => Thing::Reel,
        "music" => Thing::Horn,
        "picture" => Thing::Camera,
        "document" => Thing::Book,
        "archive" => Thing::Chest,
        "program" => Thing::Press,
        "disc" => Thing::Disc,
        _ => Thing::Phial,
    }
}

/// What it is, its name, its size and when it was done.
fn niche(state: &State, look: &Look, download: &Download, size: (f32, f32)) -> El {
    let theme = &look.theme;
    let id = download.id;
    let on = state.selection.has(id);
    let missing = download.missing;
    let own =
        object(look, thing_of(state, download), OBJECT).opacity(if missing { 0.35 } else { 1.0 });
    let name = words(
        &*download.name,
        type_::NAME,
        if missing { theme.ink_soft } else { theme.title },
    )
    .max_lines(2)
    .help_when_truncated(&*download.name);
    let at = LocalTime::at(download.finished);
    let at = figures::clock(at.hour * 60 + at.minute);
    let size_of = download.size.map(|size| state.units().size(size));
    let size_of = size_of.unwrap_or_default();
    let about = if missing {
        line("The file is gone", type_::SECOND, theme.wound)
    } else {
        line(&*size_of, type_::SECOND, theme.ink_soft)
    };
    let about = beside(space::GAP)
        .w_full()
        .child(about.grow(1.0))
        .child(uncut(&*at, type_::SECOND, theme.ink_faint).align(Align::End));
    let text = below(space::TIGHT)
        .a11y_hidden()
        .grow(1.0)
        .min_w(0.0)
        .child(name)
        .child(about);
    let action = if missing {
        Button::sign(look, format!("act/{id}"), Sign::Retry, "Download again")
            .on_press(move |state: &mut State| state.send(Msg::Restart { ids: vec![id] }))
    } else {
        Button::sign(look, format!("act/{id}"), Sign::Folder, "Show in folder")
            .keys(caps(Command::Reveal))
            .on_press(move |state: &mut State, tx: &mut Tx| {
                state.selection.only(id);
                state.watch();
                state.run(Command::Reveal, tx);
            })
    };
    let told = if missing { "the file is gone" } else { &*at };
    let ground = rune::row()
        .w(size.0)
        .h(size.1)
        .px(space::GAP)
        .items_center()
        .gap(space::GAP);
    let niche = chosen(look, ground, on)
        .child(own)
        .child(text)
        .child(action);
    look.motion
        .cell(blades::answers(niche, state, download, told))
}
