//! Everything there is, on one page: `cargo run --example gallery --features devtools`.
//!
//! With `--features snap` it draws a picture instead of opening a window, as
//! `-- --snap out.png --scene pieces --look carmilla --scale 2`. Without a scene it shows the
//! controls.

use bloodlust_art::widgets::{
    self, Button, Column, Dialog, Field, Item, Line, Menu, Place, Segment, Slider, Tone,
};
use bloodlust_art::{
    Around, Blade, BladeState, FOOT, Hand, Heart, Lancet, Look, Palette, SIDE, Samples, Sign,
    Slice, SliceState, Slices, TOP, Thing, Tide, chalice, cracked_heart, familiar, lancet, object,
    sign, type_, watch,
};
use rune::{Align, App, AppSpec, Cx, El, Live, TextEdit};

const SIZE: (f32, f32) = (1280.0, 900.0);

type Page = fn(&State, &Look) -> El;

struct State {
    page: Page,
    on: bool,
    chosen: usize,
    speed: f64,
    night: [u16; 2],
    text: TextEdit,
    empty: TextEdit,
    level: Live<f32>,
    pace: Live<f32>,
    tide: Tide,
    shares: [Live<f32>; 9],
    samples: Samples,
    slices: Slices,
}

impl State {
    fn new() -> Self {
        let samples = Samples::new(240);
        for step in 0..240_u16 {
            let at = f32::from(step);
            let speed = 40.0 + 22.0 * (at * 0.05).sin() + 9.0 * (at * 0.31).sin() + at * 0.1;
            samples.push(if step % 57 == 0 { speed * 0.4 } else { speed });
        }
        let slices = Slices::default();
        slices.set(&file());
        Self {
            page: controls,
            on: true,
            chosen: 1,
            speed: 6.0,
            night: [22 * 60 + 30, 6 * 60 + 15],
            text: TextEdit::new("https://example.org/nocturne/the-long-night.iso"),
            empty: TextEdit::new(""),
            level: Live::new(0.62),
            pace: Live::new(0.6),
            tide: Tide::default(),
            shares: [0.0, 0.04, 0.64, 0.4, 0.33, 0.99, 1.0, 0.52, 0.5].map(Live::new),
            samples,
            slices,
        }
    }
}

/// A file of 4000 with eight lanes at work on it.
fn file() -> Vec<Slice> {
    let ends = [500, 900, 1400, 2000, 2300, 2900, 3500, 4000];
    let mut from = 0;
    let slices = ends
        .into_iter()
        .zip([1.0, 0.7, 0.35, 0.9, 1.0, 0.0, 0.5, 0.2]);
    slices
        .map(|(until, share)| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss,
                reason = "made up"
            )]
            let at = from + ((until - from) as f32 * share) as u64;
            let state = match share {
                1.0 => SliceState::Done,
                0.0 => SliceState::Connecting,
                _ => SliceState::Flowing,
            };
            let slice = Slice {
                from,
                at,
                until,
                state,
            };
            from = until;
            slice
        })
        .collect()
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let words: Vec<String> = rune::extra_args().to_vec();
    let after = |name: &str| {
        let at = words.iter().position(|word| word == name)?;
        words.get(at + 1).cloned()
    };
    let palette = after("--look").unwrap_or_default();
    let around = Around {
        // A picture shows it as it is with a graphics card, unless asked otherwise.
        liquid: !words.iter().any(|word| word == "--plain"),
        active: true,
        ..Around::of(cx)
    };
    let pace = after("--motion").unwrap_or_else(|| "full".to_owned());
    let look = Look::new(&palette, &pace, &around);
    cx.reduced_motion(look.motion.is_reduced());
    cx.help_look(widgets::help_look(&look));
    rune::el()
        .w_full()
        .h_full()
        .child(bloodlust_art::backdrop(&look))
        .child(
            widgets::scrolling((state.page)(state, &look).padding(20.0).w_full()).pin(
                Some(SIDE),
                Some(TOP),
                Some(SIDE),
                Some(FOOT),
            ),
        )
        .child(bloodlust_art::frame(&look, "BloodLust", true, [0.0, 128.0]))
}

const STATES: [(BladeState, Sign, &str); 9] = [
    (BladeState::Resting, Sign::Document, "Resting"),
    (BladeState::Waiting, Sign::Archive, "Waiting"),
    (BladeState::Running, Sign::Film, "Running"),
    (BladeState::Paused, Sign::Music, "Paused"),
    (BladeState::Retrying, Sign::Picture, "Retrying"),
    (BladeState::Finishing, Sign::Disc, "Finishing"),
    (BladeState::Finished, Sign::Program, "Finished"),
    (BladeState::Failed, Sign::Document, "Failed"),
    (BladeState::Running, Sign::Film, "Unmeasured"),
];

fn pieces(state: &State, look: &Look) -> El {
    let heart = Heart {
        level: &state.level,
        pace: &state.pace,
        tide: &state.tide,
        alive: true,
    };
    let still = Heart {
        alive: false,
        ..heart
    };
    let blades = STATES.iter().zip(&state.shares).enumerate();
    let blades = blades.map(|(index, ((now, sign, name), share))| {
        let blade = Blade {
            state: *now,
            share,
            tide: &state.tide,
            chosen: index == 2,
            measured: *name != "Unmeasured",
            sign: Some(*sign),
        };
        widgets::beside(16.0)
            .w_full()
            .child(widgets::uncut(*name, type_::META, look.theme.ink_soft).w(80.0))
            .child(
                bloodlust_art::blade(look, &format!("blade/{index}"), name, blade, 64.0).grow(1.0),
            )
    });
    let thin = Blade {
        state: BladeState::Running,
        share: &state.shares[2],
        tide: &state.tide,
        chosen: false,
        measured: true,
        sign: None,
    };
    let left = widgets::below(12.0)
        .child(
            widgets::beside(20.0)
                .child(bloodlust_art::heart(
                    look,
                    "heart",
                    "All downloads",
                    heart,
                    300.0,
                ))
                .child(bloodlust_art::heart(
                    look,
                    "still",
                    "All downloads",
                    still,
                    140.0,
                ))
                .child(bloodlust_art::heart(
                    look,
                    "small",
                    "All downloads",
                    heart,
                    72.0,
                )),
        )
        .children(blades)
        .child(bloodlust_art::blade(look, "thin", "Thin", thin, 10.0));
    let right = rune::col()
        .gap(20.0)
        .items_center()
        .child(bloodlust_art::rose(
            look,
            "rose",
            "Parts",
            &state.slices,
            420.0,
        ))
        .child(
            widgets::beside(24.0)
                .child(bloodlust_art::dial(
                    look,
                    "dial",
                    "Night",
                    state.night,
                    240.0,
                    |state: &mut State, night, _, _| state.night = night,
                ))
                .child(bloodlust_art::seal(look, "seal", 96.0, false)),
        )
        .child(rune::el().w(420.0).h(90.0).child(bloodlust_art::trace(
            look,
            "trace",
            &state.samples,
        )));
    rune::row()
        .gap(40.0)
        .child(left.grow(1.0).min_w(0.0))
        .child(right)
}

/// The orb alone, alive and at rest, at the size of a page and small.
fn orb(state: &State, look: &Look) -> El {
    let own = Heart {
        level: &state.level,
        pace: &state.pace,
        tide: &state.tide,
        alive: true,
    };
    let still = Heart {
        alive: false,
        ..own
    };
    widgets::beside(20.0)
        .child(bloodlust_art::heart(
            look,
            "orb",
            "All downloads",
            own,
            340.0,
        ))
        .child(bloodlust_art::heart(
            look,
            "still",
            "All downloads",
            still,
            190.0,
        ))
        .child(bloodlust_art::heart(
            look,
            "small",
            "All downloads",
            own,
            72.0,
        ))
}

fn signs(_: &State, look: &Look) -> El {
    let theme = &look.theme;
    let all = Sign::ALL.iter().map(|own| {
        rune::col()
            .w(86.0)
            .items_center()
            .gap(6.0)
            .child(sign(*own, 40.0, theme.ink))
            .child(
                widgets::beside(8.0)
                    .child(sign(*own, 24.0, theme.silver()))
                    .child(sign(*own, 16.0, theme.ink)),
            )
            .child(widgets::uncut(
                format!("{own:?}"),
                type_::META,
                theme.ink_faint,
            ))
    });
    rune::row().flex_wrap().gap(16.0).children(all)
}

fn letters(_: &State, look: &Look) -> El {
    let theme = &look.theme;
    let styles = [
        ("Display", type_::DISPLAY),
        ("Title", type_::TITLE),
        ("Heading", type_::HEADING),
        ("Name", type_::NAME),
        ("Section", type_::SECTION),
        ("Body", type_::BODY),
        ("Label", type_::LABEL),
        ("Second", type_::SECOND),
        ("Meta", type_::META),
        ("Number", type_::NUMBER),
    ];
    let rows = styles.map(|(name, font)| {
        widgets::beside(24.0)
            .child(widgets::uncut(name, type_::META, theme.ink_faint).w(80.0))
            .child(widgets::uncut(
                "The Hunt begins at 22:30, 1 048 576 bytes",
                font,
                theme.ink,
            ))
            .child(widgets::uncut(
                "Zuflucht für Übermüde",
                font,
                theme.ink_soft,
            ))
    });
    widgets::below(14.0).children(rows)
}

fn controls(state: &State, look: &Look) -> El {
    let press = |state: &mut State| state.on = !state.on;
    let buttons = widgets::beside(12.0)
        .flex_wrap()
        .child(
            Button::main(look, "b1", "Begin the hunt")
                .with(Sign::Drop)
                .on_press(press),
        )
        .child(
            Button::plain(look, "b2", "Choose folder")
                .with(Sign::Folder)
                .on_press(press),
        )
        .child(Button::plain(look, "b3", "Holds").on(true).on_press(press))
        .child(Button::second(look, "b0", "Look again").on_press(press))
        .child(Button::quiet(look, "b4", "Later").on_press(press))
        .child(
            Button::danger(look, "b5", "Remove")
                .with(Sign::Trash)
                .on_press(press),
        )
        .child(
            Button::main(look, "b6", "Not now")
                .disabled(true)
                .on_press(press),
        )
        .child(
            Button::plain(look, "b7", "Looking")
                .busy(true)
                .on_press(press),
        )
        .child(
            Button::sign(look, "b8", Sign::Pause, "Pause")
                .keys("Space")
                .on_press(press),
        )
        .child(
            Button::sign(look, "b9", Sign::Link, "New link")
                .on(true)
                .on_press(press),
        );
    let toggles = widgets::beside(16.0)
        .flex_wrap()
        .child(widgets::switch(look, "s1", "On", state.on).on_press(press))
        .child(widgets::switch(look, "s2", "Off", !state.on).on_press(press))
        .child(widgets::checkbox(look, "c1", "Delete the files too", true).on_press(press))
        .child(widgets::checkbox(look, "c2", "Ask every time", false).on_press(press))
        .child(widgets::checkbox(look, "c3", "All of them", None).on_press(press))
        .child(widgets::segments(
            look,
            "seg",
            "List",
            &[
                Segment::sign(Sign::Blades, "Blades"),
                Segment::sign(Sign::Ledger, "Ledger"),
                Segment::sign(Sign::Windows, "Windows"),
            ],
            state.chosen,
            |state: &mut State, index, _| state.chosen = index,
        ))
        .child(widgets::segments(
            look,
            "seg2",
            "Motion",
            &[
                Segment::words("Full"),
                Segment::words("Calm"),
                Segment::words("None"),
            ],
            state.chosen,
            |state: &mut State, index, _| state.chosen = index,
        ));
    let fields = widgets::beside(12.0)
        .child(
            Field::new(look, "f1", &state.text, "Link")
                .sign(Sign::Link)
                .clear(|state: &mut State, _| state.text = TextEdit::new(""))
                .el(|input| input.on_edit(|state: &mut State| &mut state.text))
                .w(320.0),
        )
        .child(
            Field::new(look, "f2", &state.empty, "Search")
                .sign(Sign::Search)
                .placeholder("Search")
                .el(|input| input.on_edit(|state: &mut State| &mut state.empty))
                .w(190.0),
        )
        .child(
            Field::new(look, "f3", &state.empty, "Speed")
                .invalid(true)
                .placeholder("0")
                .el(|input| input.on_edit(|state: &mut State| &mut state.empty))
                .w(130.0),
        )
        .child(widgets::select(look, "sel", "Coven", "The night shift", false).w(180.0));
    let values = widgets::beside(20.0)
        .child(
            rune::el().w(300.0).child(
                Slider::new(look, "sl", "Thirst", state.speed, [0.0, 100.0])
                    .steep()
                    .on_change(|state: &mut State, value, _, _| state.speed = value),
            ),
        )
        .child(widgets::stepper(
            look,
            "st",
            "Lanes",
            8,
            "8",
            [1, 32],
            |_: &mut State, _, _| (),
        ))
        .child(widgets::keycap(look, "Ctrl Shift V"));
    let names = [
        ("Mo", "Monday"),
        ("Tu", "Tuesday"),
        ("We", "Wednesday"),
        ("Th", "Thursday"),
        ("Fr", "Friday"),
        ("Sa", "Saturday"),
        ("Su", "Sunday"),
    ];
    let on = [true, true, false, true, true, false, false];
    let days = widgets::days(look, "days", names, on, |_: &mut State, _, _| ());
    let swatches = widgets::beside(14.0).children(Palette::ALL.map(|palette| {
        widgets::swatch(look, palette.key(), palette, palette == look.theme.palette).on_press(press)
    }));
    let columns = widgets::beside(24.0)
        .child(widgets::column(
            look,
            "k1",
            Column {
                words: "Name",
                sorted: Some(true),
                at_end: false,
            },
        ))
        .child(widgets::column(
            look,
            "k2",
            Column {
                words: "Size",
                sorted: None,
                at_end: true,
            },
        ));
    let panel = widgets::backed(look, widgets::below(2.0).padding(22.0))
        .child(widgets::section(look, "Downloads", None))
        .child(widgets::setting(
            look,
            "At once",
            "How many downloads run beside each other",
            widgets::stepper(
                look,
                "st2",
                "At once",
                3,
                "3",
                [1, 20],
                |_: &mut State, _, _| (),
            ),
        ))
        .child(widgets::setting(
            look,
            "Date of the file",
            "As the server has it",
            widgets::switch(look, "s3", "Date", true).on_press(press),
        ));
    let item = |sign, name, plain, count, on| Item {
        sign,
        name,
        plain,
        count,
        on,
    };
    let rail = rune::col()
        .w(210.0)
        .gap(4.0)
        .child(widgets::rail_item(
            look,
            "r1",
            item(Sign::Hunt, "The Hunt", "Downloads", "12", true),
            true,
        ))
        .child(widgets::rail_item(
            look,
            "r2",
            item(Sign::Crypt, "Crypt", "Finished", "128", false),
            true,
        ))
        .child(widgets::rail_item(
            look,
            "r3",
            item(Sign::Coven, "Covens", "Queues", "", false),
            true,
        ))
        .child(widgets::rail_item(
            look,
            "r4",
            item(Sign::Sanctum, "Sanctum", "Settings", "", false),
            true,
        ));
    let show = Button::quiet(look, "show", "Show").on_press(press);
    let toasts = [
        widgets::toast(look, "good", Tone::Good, "The file is there.", Some(show)),
        widgets::toast(look, "bad", Tone::Bad, "The link is no longer good.", None),
    ];
    let main = widgets::below(20.0)
        .grow(1.0)
        .min_w(0.0)
        .child(widgets::page_head(
            look,
            "The Hunt",
            "Downloads",
            [Button::main(look, "add", "Add a link")
                .with(Sign::Plus)
                .on_press(press)],
        ))
        .children([
            buttons, toggles, fields, values, days, columns, panel, swatches,
        ])
        .children(toasts);
    rune::row().gap(32.0).child(rail).child(main)
}

fn floats(state: &State, look: &Look) -> El {
    let dialog = Dialog::new(look, "dialog", "Remove three downloads?")
        .body(
            widgets::below(10.0)
                .child(widgets::words(
                    "The files stay where they are. You can take this back for a while.",
                    type_::BODY,
                    look.theme.ink_soft,
                ))
                .child(widgets::checkbox(
                    look,
                    "too",
                    "Delete the files too",
                    false,
                )),
        )
        .foot([
            Button::quiet(look, "no", "Keep").el(),
            Button::danger(look, "yes", "Remove").el(),
        ])
        .el(|_: &mut State, _| ());
    let menu = Menu::new(look, "menu", Place::Key("anchor".to_owned(), Align::Start))
        .lines([
            Line::head("The long night"),
            Line::new("Pause").sign(Sign::Pause).keys("Space"),
            Line::new("Open folder").sign(Sign::Folder),
            Line::new("Copy link").sign(Sign::Link).keys("Ctrl C"),
            Line::rule(),
            Line::new("Start it again").sign(Sign::Retry).disabled(true),
            Line::new("Remove").sign(Sign::Trash).keys("Del").danger(),
        ])
        .el(|_: &mut State, _, _| (), |_: &mut State, _| ());
    let wide = Dialog::new(look, "wide", "Add links")
        .wide()
        .body(
            Field::new(look, "links", &state.text, "Links")
                .lines(4)
                .el(|input| input.on_edit(|state: &mut State| &mut state.text)),
        )
        .foot([
            Button::quiet(look, "no", "Cancel").el(),
            Button::second(look, "later", "Look first").el(),
            Button::main(look, "yes", "Begin").with(Sign::Drop).el(),
        ])
        .el(|_: &mut State, _| ());
    let show = match state.chosen {
        1 => dialog,
        2 => wide,
        _ => menu,
    };
    rune::el()
        .size(look.width - 56.0, look.height - 56.0)
        .child(Button::plain(look, "anchor", "More").el())
        .child(widgets::dark(look, "dark", matches!(state.chosen, 1 | 2)))
        .child(show)
}

/// What the panel beside a list and the settings are made of.
fn panels(state: &State, look: &Look) -> El {
    let facts = [
        ("Size", "4.7 GB"),
        ("Speed", "41.2 MB/s"),
        ("From", "https://example.org/nocturne/the-long-night.iso"),
        ("Began", "22:31"),
    ];
    let facts = facts.map(|(name, value)| {
        widgets::fact_of(
            look,
            name,
            widgets::line(value, type_::LABEL, look.theme.ink),
        )
    });
    let details = widgets::crested(look, widgets::below(6.0).w(360.0).padding(26.0))
        .child(widgets::heading(look, "Details").my(10.0))
        .children(facts)
        .child(
            rune::row().w_full().pt(18.0).justify_center().child(
                widgets::beside(8.0)
                    .child(
                        Button::plain(look, "p1", "Open folder")
                            .with(Sign::Folder)
                            .el(),
                    )
                    .child(Button::plain(look, "p2", "Copy").small().el())
                    .child(Button::main(look, "p3", "Go").small().el()),
            ),
        );
    let parts = [
        Segment {
            sign: Some(Sign::Download),
            words: "Downloads",
            bare: false,
        },
        Segment {
            sign: Some(Sign::Download),
            words: "Speed and night",
            bare: false,
        },
        Segment {
            sign: Some(Sign::Globe),
            words: "Network",
            bare: false,
        },
        Segment {
            sign: Some(Sign::Paint),
            words: "Appearance",
            bare: false,
        },
    ];
    let choose = |state: &mut State, index, _: &mut rune::Tx| state.chosen = index;
    let tabs = widgets::side_tabs(look, "parts", "Settings", &parts, state.chosen, choose);
    let rows = ["nocturne.flac", "moonrise.bin", "the-long-night.iso"];
    let rows = rows.iter().enumerate().map(|(index, name)| {
        let row = widgets::beside(8.0).h(34.0).px(18.0).child(widgets::line(
            *name,
            type_::BODY,
            look.theme.ink,
        ));
        widgets::chosen_line(look, row, index == 1)
    });
    let settings = widgets::backed(look, widgets::below(4.0).padding(20.0))
        .child(widgets::section(look, "Downloads", None))
        .child(widgets::setting(
            look,
            "Ask before a download",
            "Shows the name and the folder first",
            widgets::switch(look, "s9", "Ask", state.on)
                .on_press(|state: &mut State| state.on = !state.on),
        ))
        .child(widgets::section(look, "Limit", None))
        .child(
            Slider::new(look, "drained", "Limit", 40.0, [0.0, 100.0])
                .drained(true)
                .on_change(|_: &mut State, _, _, _| ()),
        )
        .children(rows);
    rune::row()
        .gap(32.0)
        .pt(24.0)
        .child(tabs.w(190.0))
        .child(settings.grow(1.0).min_w(0.0))
        .child(details)
}

fn windows(_: &State, look: &Look) -> El {
    let shares = [
        (BladeState::Waiting, 0.0),
        (BladeState::Running, 0.08),
        (BladeState::Running, 0.31),
        (BladeState::Paused, 0.5),
        (BladeState::Running, 0.77),
        (BladeState::Failed, 0.6),
        (BladeState::Finished, 1.0),
    ];
    let window = |(seed, (state, share)): (u64, (BladeState, f32)), height: f32| {
        let own = Lancet {
            state,
            share: &Live::new(share),
            measured: true,
            seed,
        };
        lancet(look, &format!("{height}/{seed}"), "A window", own, height)
    };
    let row = |height: f32| {
        widgets::beside(18.0).children((0..).zip(shares).map(|own| window(own, height)))
    };
    let relics = widgets::beside(40.0)
        .child(chalice(look, 200.0, false))
        .child(chalice(look, 200.0, true))
        .child(cracked_heart(look, 200.0))
        .child(chalice(look, 96.0, true))
        .child(cracked_heart(look, 96.0));
    let looks = widgets::beside(14.0).children(Palette::ALL.map(|palette| {
        widgets::swatch(look, palette.key(), palette, palette == look.theme.palette)
    }));
    widgets::below(24.0)
        .child(widgets::beside(40.0).child(row(176.0)).child(row(110.0)))
        .child(relics)
        .child(looks)
}

/// The large signs, and what hangs, counts down and seals.
fn things(state: &State, look: &Look) -> El {
    let row = |size: f32| {
        widgets::beside(18.0).children(Thing::ALL.map(|thing| object(look, thing, size)))
    };
    let queues = [
        ("Main", Sign::Drop, true),
        ("Films for the weekend", Sign::Film, false),
        ("Night", Sign::Moon, true),
    ];
    let hung = widgets::beside(20.0).children(queues.map(|(name, own, lit)| {
        widgets::beside(8.0)
            .child(widgets::pennant(look, own, lit))
            .child(widgets::line(name, type_::LABEL, look.theme.ink).max_w(110.0))
    }));
    let hand = Hand::default();
    hand.set(0.62);
    let heart = Heart {
        level: &state.level,
        pace: &state.pace,
        tide: &state.tide,
        alive: true,
    };
    let small = familiar::familiar(look, "familiar", heart, &Live::new([0.0, 0.62]));
    let buttons = familiar::BUTTONS
        .into_iter()
        .zip([Sign::Pause, Sign::Windows, Sign::Close])
        .map(|([x, y, ..], own)| {
            Button::sign(look, format!("{own:?}"), own, "Do it")
                .on_iron()
                .el()
                .absolute(x, y)
        });
    let below = widgets::beside(40.0)
        .child(small.children(buttons))
        .child(watch(look, "watch", &hand, 170.0))
        .child(bloodlust_art::seal(look, "seal", 120.0, true))
        .child(bloodlust_art::seal(look, "seal-small", 64.0, true));
    widgets::below(24.0)
        .child(row(96.0))
        .child(row(48.0))
        .child(widgets::rod(look, hung).w(620.0))
        .child(below)
}

/// The tall panel of the first start.
fn first(_: &State, look: &Look) -> El {
    let theme = &look.theme;
    let inside = rune::col()
        .w(440.0)
        .h(380.0)
        .padding(44.0)
        .items_center()
        .gap(20.0)
        .child(widgets::words(
            "The night is yours",
            type_::DISPLAY,
            theme.title,
        ))
        .child(widgets::words(
            "Paste a link, drop one on the window, or send it from your browser.",
            type_::BODY,
            theme.ink_soft,
        ))
        .child(Button::main(look, "begin", "Begin the hunt").el());
    rune::row()
        .w_full()
        .justify_center()
        .child(widgets::shrine(look, inside))
}

fn emptiness(_: &State, look: &Look) -> El {
    let add = Button::main(look, "add", "Add a link")
        .with(Sign::Plus)
        .el();
    widgets::empty(
        look,
        Sign::Bat,
        "The night is young",
        "Paste a link anywhere, or drop one here.",
        Some(add),
    )
    .h(look.height - 56.0)
}

type Scene = (&'static str, fn(&mut State));

const SCENES: &[Scene] = &[
    ("controls", |state| state.page = controls),
    ("things", |state| state.page = things),
    ("first", |state| state.page = first),
    ("pieces", |state| state.page = pieces),
    ("orb", |state| {
        state.page = orb;
        state.level = Live::new(0.35);
    }),
    ("orb-high", |state| {
        state.page = orb;
        state.level = Live::new(0.68);
    }),
    ("signs", |state| state.page = signs),
    ("letters", |state| state.page = letters),
    ("dialog", |state| state.page = floats),
    ("panels", |state| state.page = panels),
    ("wide", |state| {
        state.page = floats;
        state.chosen = 2;
    }),
    ("menu", |state| {
        state.page = floats;
        state.chosen = 0;
    }),
    ("windows", |state| state.page = windows),
    ("empty", |state| state.page = emptiness),
];

fn main() {
    App::new(AppSpec::<State> {
        fonts: &type_::FONTS,
        families: type_::FAMILIES,
        #[cfg(feature = "snap")]
        scenes: SCENES,
        ..AppSpec::new("Gallery", SIZE, State::new, view)
    })
    .run();
}
