//! The familiar: a small window over all others, with the heart, how fast everything is, and what
//! one wants without the large window. It takes links that are dropped on it.
//!
//! It has no frame and no ground, so the desktop is seen beside it. Where a system cannot do that,
//! or a person has asked for less of it, it gets a plain ground of its own.

pub(crate) use bloodlust_art::familiar::SIZE;
use bloodlust_art::familiar::{BUTTONS, COUNT, ORB, familiar};
use bloodlust_art::widgets::{Button, uncut};
use bloodlust_art::{Heart, Look, Sign, type_};
use bloodlust_link::protocol::{Msg, Via};
use rune::{Cx, El, SharedWindowSpec, Tx, WindowHandle, WindowOptions};

use crate::app::State;
use crate::dropped::drop_files;
use crate::figures;
use crate::list::Filter;
use crate::view::{around, zoom};
use crate::window;

/// The window that was opened last, which may be closed.
#[derive(Default)]
pub(crate) struct Familiar(Option<WindowHandle>);

impl Familiar {
    pub(crate) fn is_there(&self) -> bool {
        self.0.as_ref().is_some_and(|window| !window.is_closed())
    }

    fn close(&mut self) {
        if let Some(window) = self.0.take() {
            window.close();
        }
    }
}

impl State {
    /// Calls it, or sends it away.
    pub(crate) fn turn_familiar(&mut self, tx: &mut Tx) {
        if self.familiar.is_there() {
            self.familiar.close();
        } else {
            let part = zoom(self);
            let size = (SIZE.0 * part, SIZE.1 * part);
            self.familiar.0 = Some(tx.open_shared_window(spec(size)));
        }
    }
}

fn spec(size: (f32, f32)) -> SharedWindowSpec<State> {
    let mut options = WindowOptions::default().min_size(size).max_size(size);
    options.transparent = true;
    options.borderless = true;
    options.always_on_top = true;
    options.resizable = false;
    let spec = SharedWindowSpec::new("familiar", "BloodLust, small", size, view)
        .options(options)
        .open_inactive()
        .poll(State::poll)
        .on_placement(|_, placement, _| {
            window::note_familiar(&placement);
            false
        });
    match window::place_of_familiar() {
        Some(at) => spec.logical_position(at),
        None => spec,
    }
}

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    cx.zoom(zoom(state));
    let look = &state.look_of(&around(cx));
    cx.reduced_motion(look.motion.is_reduced());
    let whole = rune::el()
        .key("familiar")
        .size(SIZE.0, SIZE.1)
        .role("region")
        .label("BloodLust")
        .window_drag_only()
        .on_drop_text(|state: &mut State, text: &str, _: &mut Tx| {
            window::show();
            state.offer(Via::Drop, text);
        })
        .on_drop_files(|state: &mut State, files, tx: &mut Tx| {
            window::show();
            drop_files(state, files, tx);
        });
    let whole = if cx.system_reduced_transparency() {
        whole.fill(look.theme.vault)
    } else {
        whole
    };
    whole
        .child(metal(state, look))
        .child(speed(state, look))
        .children(count(state, look))
        .children(buttons(state, look))
}

/// The heart in its setting, with a tick for every part of what is there.
fn metal(state: &State, look: &Look) -> El {
    let flow = &state.moves.flow;
    let own = Heart {
        level: &flow.level,
        pace: &flow.pace,
        tide: &state.moves.tide,
        alive: state.core.pulse.running > 0,
    };
    familiar(look, "familiar/metal", own, &flow.reach).absolute(0.0, 0.0)
}

fn at([x, y, wide, high]: [f32; 4]) -> El {
    rune::col().absolute(x, y).size(wide, high).center()
}

/// How fast everything is, on the glass.
fn speed(state: &State, look: &Look) -> El {
    let [number, unit] = &state.moves.flow.speed;
    let theme = &look.theme;
    at(ORB)
        .inert()
        .instant_changes()
        .child(uncut("", type_::NAME, theme.title).live_text_reflow(number))
        .child(uncut("", type_::META, theme.ink).live_text_reflow(unit))
}

/// How many run, if any do.
fn count(state: &State, look: &Look) -> Option<El> {
    let many = state.list.total().of(Filter::Running);
    let text = figures::grouped(many);
    let said = figures::count(many, "download is running", "downloads are running");
    (many > 0).then(|| {
        let text = uncut(text, type_::LABEL, look.theme.on_blood).a11y_hidden();
        at(COUNT).role("img").label(said).child(text)
    })
}

fn buttons(state: &State, look: &Look) -> [El; 3] {
    let (sign, name, all) = if state.list.total().left() > 0 {
        (Sign::Pause, "Pause all", Msg::PauseAll)
    } else {
        (Sign::Play, "Resume all", Msg::ResumeAll)
    };
    let all = Button::sign(look, "familiar/all", sign, name)
        .on_iron()
        .on_press(move |state: &mut State| state.send(all.clone()));
    let window = Button::sign(look, "familiar/window", Sign::Windows, "Open the window")
        .on_iron()
        .on_press(|_: &mut State| window::show());
    let close = Button::sign(
        look,
        "familiar/close",
        Sign::Close,
        "Close the small window",
    )
    .on_iron()
    .on_press(|state: &mut State, tx: &mut Tx| state.turn_familiar(tx));
    let [first, second, third] = BUTTONS;
    [
        at(first).key("first").child(all),
        at(second).key("second").child(window),
        at(third).key("third").child(close),
    ]
}
