//! The kinds of rows that the settings are made of. The control of each changes the settings by
//! itself.

use bloodlust_art::widgets::{
    Line, Segment, below, segments, select, setting, stepper, switch, uncut,
};
use bloodlust_art::{Look, space, type_};
use bloodlust_link::protocol::Settings;
use rune::{El, Tx};

use crate::app::{Menu, State};
use crate::menu;

/// How wide a control is that could have any width. They stand in one column.
const WIDE: f32 = 280.0;

/// The slots of this page that open a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    SmallestPart,
    Allocate,
    After,
}

/// A setting whose control takes the width it is given: a field, or a slot with a menu.
pub(super) fn filled(look: &Look, name: &str, hint: &str, control: El) -> El {
    let slot = rune::row().w(WIDE).max_w_full().shrink_by(0.0);
    setting(look, name, hint, slot.child(control))
}

/// Something that is so or is not. `of` finds it in the settings.
pub(super) fn turned(
    state: &State,
    look: &Look,
    key: &str,
    [name, hint]: [&str; 2],
    of: fn(&mut Settings) -> &mut bool,
) -> El {
    let on = state.setting(|settings| *of(settings)).unwrap_or(false);
    let key = format!("sanctum/{key}");
    let control = switch(look, &key, name, on).on_press(move |state: &mut State| {
        state.change(|settings| {
            let own = of(settings);
            *own = !*own;
        });
    });
    setting(look, name, hint, control)
}

pub(super) fn counted(
    state: &State,
    look: &Look,
    key: &str,
    [name, hint]: [&str; 2],
    range: [u32; 2],
    of: fn(&mut Settings) -> &mut u32,
) -> El {
    let now = state.setting(|settings| *of(settings)).unwrap_or(range[0]);
    let key = format!("sanctum/{key}");
    let shown = now.to_string();
    let change = move |state: &mut State, now, _: &mut Tx| {
        state.change(|settings| *of(settings) = now);
    };
    let control = stepper(look, &key, name, now, &shown, range, change);
    setting(look, name, hint, control)
}

/// One of a few, all of them seen.
pub(super) fn one_of<T: Copy + PartialEq + 'static>(
    state: &State,
    look: &Look,
    key: &str,
    words: [&str; 2],
    all: &'static [(T, &'static str)],
    of: fn(&mut Settings) -> &mut T,
) -> El {
    let now = state.setting(|settings| *of(settings));
    let set = move |one: &T, settings: &mut Settings| *of(settings) = *one;
    seen(look, key, words, all, |one| Some(*one) == now, set)
}

/// One of a few that the settings know by a name.
pub(super) fn named(
    state: &State,
    look: &Look,
    key: &str,
    words: [&str; 2],
    all: &'static [(&'static str, &'static str)],
    of: fn(&mut Settings) -> &mut String,
) -> El {
    let now = state.setting(|settings| of(settings).clone());
    let set = move |one: &&'static str, settings: &mut Settings| (*one).clone_into(of(settings));
    seen(
        look,
        key,
        words,
        all,
        |one| Some(*one) == now.as_deref(),
        set,
    )
}

fn seen<T: 'static>(
    look: &Look,
    key: &str,
    [name, hint]: [&str; 2],
    all: &'static [(T, &'static str)],
    holds: impl Fn(&T) -> bool,
    set: impl Fn(&T, &mut Settings) + 'static,
) -> El {
    let at = all.iter().position(|(one, _)| holds(one));
    let items: Vec<Segment<'_>> = all.iter().map(|(_, words)| Segment::words(words)).collect();
    let choose = move |state: &mut State, at: usize, _: &mut Tx| {
        if let Some((one, _)) = all.get(at) {
            state.change(|settings| set(one, settings));
        }
    };
    let key = format!("sanctum/{key}");
    let control = segments(look, &key, name, &items, at.unwrap_or_default(), choose);
    setting(look, name, hint, control)
}

/// One of several, in a menu.
pub(super) fn picked<T: Copy + PartialEq + 'static>(
    state: &State,
    look: &Look,
    choice: Choice,
    [name, hint]: [&str; 2],
    all: &'static [(T, &'static str)],
    of: fn(&mut Settings) -> &mut T,
) -> El {
    let own = Menu::Setting(choice);
    let now = state.setting(|settings| *of(settings));
    let shown = all.iter().find(|(one, _)| Some(*one) == now);
    let shown = shown.map_or("", |(_, words)| words);
    let key = format!("sanctum/{choice:?}");
    let open = state.menu.as_ref() == Some(&own);
    let slot = select(look, &key, name, shown, open)
        .w_full()
        .on_press(menu::opens(own, &key));
    let lines = all
        .iter()
        .map(|(one, words)| Line::new(*words).checked(Some(*one) == now));
    let menu = open.then(|| {
        menu::under(state, look, &key, lines, move |state, at| {
            if let Some((one, _)) = all.get(at) {
                state.change(|settings| *of(settings) = *one);
            }
        })
    });
    filled(
        look,
        name,
        hint,
        rune::el().w_full().child(slot).children(menu),
    )
}

/// A control under its name, as wide as the page: for a path or an address.
pub(super) fn long(look: &Look, name: &str, control: El) -> El {
    below(space::TIGHT)
        .w_full()
        .py(space::TIGHT)
        .child(uncut(name, type_::LABEL, look.theme.ink))
        .child(control)
}
