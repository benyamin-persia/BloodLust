//! The places and the categories: at the side of the window, or at its foot where it is narrow.

use bloodlust_art::widgets::{
    Item, Slider, below, beside, chosen, foot_item, heading, line, rail_item, scrolling, switch,
    uncut,
};
use bloodlust_art::{Breadth, Heart, Look, Sign, heart, sign, space, type_};
use bloodlust_link::protocol::Category;
use rune::El;

use crate::app::{Page, State};
use crate::drag::{self, Over, QUEUES};
use crate::figures;
use crate::list::{Counts, Filter};
use crate::words;

/// Bytes a second between which the thirst can be set.
const LIMITS: [f64; 2] = [100_000.0, 200_000_000.0];

fn sign_of(page: Page) -> Sign {
    match page {
        Page::Hunt => Sign::Hunt,
        Page::Crypt => Sign::Crypt,
        Page::Covens => Sign::Coven,
        Page::Sanctum => Sign::Sanctum,
    }
}

/// The signs that a category can have, by the names the core keeps.
pub(crate) fn sign_named(name: &str) -> Sign {
    match name {
        "film" => Sign::Film,
        "music" => Sign::Music,
        "picture" => Sign::Picture,
        "archive" => Sign::Archive,
        "program" => Sign::Program,
        "disc" => Sign::Disc,
        _ => Sign::Document,
    }
}

fn many(count: usize) -> String {
    if count == 0 {
        String::new()
    } else {
        figures::grouped(count)
    }
}

/// Those that are not finished yet.
fn unfinished(counts: Counts) -> usize {
    counts.of(Filter::All) - counts.of(Filter::Finished)
}

fn count(state: &State, page: Page) -> String {
    many(match page {
        Page::Hunt => unfinished(state.list.total()),
        Page::Crypt => state.list.total().of(Filter::Finished),
        Page::Covens => state.core.queues.len(),
        Page::Sanctum => 0,
    })
}

/// `make` gets the key and the place, for the rail or for the foot.
fn places(state: &State, look: &Look, make: impl Fn(&str, Item<'_>) -> El) -> Vec<El> {
    Page::ALL
        .into_iter()
        .map(|page| {
            let [name, plain] = words::place(page, state.plain());
            let item = Item {
                sign: sign_of(page),
                name,
                plain,
                count: &count(state, page),
                on: state.page == page,
            };
            let key = format!("rail/{}", page.key());
            let place = make(&key, item).on_press(move |state: &mut State| state.go(page));
            if key == QUEUES {
                drag::target(place, state, look, Over::Queues)
            } else {
                place
            }
        })
        .collect()
}

/// Windows from this size on have room for the names of the places, and all that is under them.
const OPEN: (f32, f32) = (960.0, 620.0);
/// In lower ones its parts stand closer.
const LOW: f32 = 760.0;

/// Whether the rail shows more than signs. If not, the menu over the list has the rest.
pub(crate) fn is_open(look: &Look) -> bool {
    look.width >= OPEN.0 && look.height >= OPEN.1
}

/// How wide the rail is.
pub(crate) fn width(look: &Look) -> f32 {
    if is_open(look) {
        space::RAIL
    } else if look.breadth() == Breadth::Narrow {
        0.0
    } else {
        space::RAIL_SLIM
    }
}

pub(crate) fn rail(state: &State, look: &Look) -> El {
    let open = is_open(look);
    let places = places(state, look, |key, item| rail_item(look, key, item, open));
    let places = below(space::TIGHT)
        .key("rail/places")
        .role("tablist")
        .label("Places")
        .focus_group()
        .children(places);
    let rail = rune::col()
        .key("rail")
        .w(width(look))
        .h_full()
        .shrink_by(0.0)
        .px(if open { space::WIDE } else { space::SNUG })
        .py(space::WIDE)
        .gap(if look.height < LOW {
            space::WIDE
        } else {
            space::ROOM
        });
    if !open {
        return rail.child(places);
    }
    let categories = (!state.core.categories.is_empty()).then(|| categories(state, look));
    // On its own page the heart is in the head.
    let heart = (state.page != Page::Hunt).then(|| pulse(state, look));
    let foot = rune::col()
        .key("rail/foot")
        .grow(1.0)
        .shrink_by(0.0)
        .justify_end()
        .gap(space::WIDE)
        .children(heart)
        .children(thirst(state, look));
    rail.child(places).children(categories).child(foot)
}

fn categories(state: &State, look: &Look) -> El {
    let lines = state
        .core
        .categories
        .iter()
        .map(|own| category(state, look, own));
    let lines = below(0.0).role("group").label("Categories").children(lines);
    // A low window has no room for all of them.
    below(space::SNUG)
        .key("rail/categories")
        .min_h(0.0)
        .shrink()
        .child(heading(look, "Categories"))
        // Rows end where the list does, so only a deep edge tells that there are more of them.
        .child(scrolling(lines).shrink().scroll_edge_fade(space::LINE))
}

fn category(state: &State, look: &Look, own: &Category) -> El {
    let theme = &look.theme;
    let id = own.id;
    let on = state.query.category == Some(id);
    let ink = if on { theme.title } else { theme.ink_soft };
    let left = many(unfinished(state.list.in_category(Some(id))));
    let row = beside(space::GAP)
        .key(format!("category/{id}"))
        .w_full()
        .h(space::LINE)
        .px(space::GAP);
    let row = chosen(look, row, on)
        .child(sign(sign_named(&own.sign), 20.0, ink))
        .child(line(&*own.name, type_::BODY, ink).grow(1.0).min_w(0.0))
        .child(uncut(&*left, type_::META, theme.ink_faint))
        .role("button")
        .label(format!("{} {left}", own.name).trim_end().to_owned())
        .checked(on)
        .focusable(true)
        .on_press(move |state: &mut State| state.pick_category(id));
    drag::target(row, state, look, Over::Category(id))
}

/// How much all of them together may drink.
fn thirst(state: &State, look: &Look) -> Option<El> {
    let theme = &look.theme;
    let downloads = &state.core.settings.as_ref()?.downloads;
    let limited = downloads.limited;
    let said = if limited {
        state.units().speed(downloads.limit)
    } else {
        "No limit".to_owned()
    };
    let flip = switch(look, "thirst/on", "Limit the speed", limited).on_press(State::turn_limit);
    let head = beside(space::GAP)
        .w_full()
        .child(
            rune::col()
                .grow(1.0)
                .min_w(0.0)
                .child(line("Speed limit", type_::LABEL, theme.ink))
                .child(line(said, type_::SECOND, theme.ink_soft)),
        )
        .child(flip);
    #[expect(clippy::cast_precision_loss, reason = "a speed")]
    let now = downloads.limit as f64;
    let slider = Slider::new(look, "thirst", "Most bytes a second", now, LIMITS)
        .steep()
        .drained(!limited)
        .on_change(|state: &mut State, value: f64, done, _: &mut rune::Tx| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "within the limits"
            )]
            let limit = value as u64;
            let set = |settings: &mut bloodlust_link::protocol::Settings| {
                settings.downloads.limit = limit;
                settings.downloads.limited = true;
            };
            state.try_out(set, done);
        });
    Some(
        below(space::SNUG)
            .key("rail/thirst")
            .child(head)
            .child(slider),
    )
}

/// The heart and the speed, small, where the page has no other.
fn pulse(state: &State, look: &Look) -> El {
    let flow = &state.moves.flow;
    let orb = Heart {
        level: &flow.level,
        pace: &flow.pace,
        tide: &state.moves.tide,
        alive: state.core.pulse.running > 0,
    };
    let theme = &look.theme;
    let figure = line("", type_::NUMBER, theme.ink).live_text_reflow(&flow.speed[0]);
    let unit = line("", type_::SECOND, theme.ink_soft).live_text_reflow(&flow.speed[1]);
    beside(space::SNUG)
        .key("rail/pulse")
        .w_full()
        .child(heart(
            look,
            "rail/heart",
            "Everything that runs",
            orb,
            space::HILT,
        ))
        .child(
            beside(space::TIGHT)
                .instant_changes()
                .items_baseline()
                .child(figure.shrink_by(0.0))
                .child(unit),
        )
}

pub(crate) fn foot(state: &State, look: &Look) -> El {
    let rule = rune::el()
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(look.hairline())
        .fill(look.theme.line);
    rune::row()
        .key("foot")
        .w_full()
        .shrink_by(0.0)
        .fill(look.theme.vault)
        .role("tablist")
        .label("Places")
        .focus_group()
        .children(places(state, look, |key, item| foot_item(look, key, item)))
        .child(rule)
}
