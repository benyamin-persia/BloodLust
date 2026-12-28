//! How the window looks, moves and sounds.

use bloodlust_art::widgets::{section, setting, stepper, swatch, switch};
use bloodlust_art::{Look, Palette, space};
use rune::{El, Tx};

use super::control::{named, one_of, turned};
use crate::app::State;
use crate::commands::{SCALES, scale_after};

/// The theme that goes with the light and the dark of the system.
const SYSTEM: &str = "system";

pub(super) fn view(state: &State, look: &Look) -> Vec<El> {
    let motion = ["Motion", "Calm only fades. None switches instantly."];
    let plain = [
        "Plain words",
        "Downloads, Queues and Settings in place of our own names.",
    ];
    let pointer = ["Own mouse pointer", "A blade in place of the arrow."];
    let bits = ["Speeds in bits", "Mbit/s, as internet providers count."];
    let sounds = [
        "Sounds",
        "A bell when a download is finished, a knock when one failed.",
    ];
    vec![
        section(look, "Theme", None),
        themes(state, look),
        follow(state, look),
        section(look, "Window", None),
        size(state, look),
        named(state, look, "motion", motion, MOTIONS, |settings| {
            &mut settings.look.motion
        }),
        named(
            state,
            look,
            "list",
            ["Downloads as", ""],
            LISTS,
            |settings| &mut settings.look.list,
        ),
        turned(state, look, "pointer", pointer, |settings| {
            &mut settings.look.own_pointer
        }),
        section(look, "Text and numbers", None),
        turned(state, look, "plain", plain, |settings| {
            &mut settings.look.plain_words
        }),
        one_of(
            state,
            look,
            "units",
            ["Sizes in", ""],
            &[(true, "kB, MB, GB"), (false, "KiB, MiB, GiB")],
            |settings| &mut settings.look.decimal_units,
        ),
        turned(state, look, "bits", bits, |settings| {
            &mut settings.look.bits
        }),
        turned(state, look, "sounds", sounds, |settings| {
            &mut settings.look.sounds
        }),
    ]
}

type Names = &'static [(&'static str, &'static str)];

const MOTIONS: Names = &[("full", "Full"), ("calm", "Calm"), ("none", "None")];
const LISTS: Names = &[
    ("blades", "Blades"),
    ("ledger", "Table"),
    ("windows", "Grid"),
];

/// One of the themes, or that of the system.
pub(in crate::pages) fn themes(state: &State, look: &Look) -> El {
    let now = state.setting(|settings| settings.look.theme.clone());
    let now = now.unwrap_or_default();
    let themes = Palette::ALL.map(|palette| {
        let key = format!("sanctum/theme/{}", palette.key());
        swatch(look, &key, palette, now == palette.key()).on_press(move |state: &mut State| {
            state.change(|settings| palette.key().clone_into(&mut settings.look.theme));
        })
    });
    rune::row()
        .key("sanctum/themes")
        .role("radiogroup")
        .label("Theme")
        .flex_wrap()
        .gap(space::GAP)
        .py(space::SNUG)
        .children(themes)
}

fn follow(state: &State, look: &Look) -> El {
    let on = state.setting(|settings| settings.look.theme == SYSTEM);
    let on = on.unwrap_or_default();
    let name = "Follow the system";
    let next = if on { Palette::Sanguine.key() } else { SYSTEM };
    let control = switch(look, "sanctum/follow", name, on).on_press(move |state: &mut State| {
        state.change(|settings| next.clone_into(&mut settings.look.theme));
    });
    let hint = "Sanguine when it is dark, Daywalker when it is light.";
    setting(look, name, hint, control)
}

/// Goes through the same sizes as the keys do.
fn size(state: &State, look: &Look) -> El {
    let name = "Interface size";
    let now = state.setting(|settings| settings.look.scale);
    let now = now.unwrap_or(100);
    let [least, .., most] = SCALES;
    let shown = format!("{now} %");
    let change = move |state: &mut State, to, _: &mut Tx| {
        state.change(|settings| settings.look.scale = scale_after(now, to > now));
    };
    let control = stepper(
        look,
        "sanctum/scale",
        name,
        now,
        &shown,
        [least, most],
        change,
    );
    setting(look, name, "", control)
}
