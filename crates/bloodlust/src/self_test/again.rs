//! A window that is closed and opened again shows what one shows that was never closed, also when
//! something has changed in the meantime. A system that kept old pixels would be found here.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use bloodlust_link::protocol::Msg;
use rune::{CaptureError, FramePixels, Tx};

use super::{LONGEST, LOOK};
use crate::app::{Page, State};
use crate::window;

/// Long enough for a window to be gone, and for it to miss each of the changes.
const CLOSED: Duration = Duration::from_millis(300);
/// What is gone through while the window is closed. The last one is what is seen afterwards.
const PAGES: [Page; 5] = [
    Page::Crypt,
    Page::Covens,
    Page::Hunt,
    Page::Crypt,
    Page::Sanctum,
];

/// How often it is tried. While the graphics card is not ready the first pictures are painted
/// without it, and those are not the same to the last pixel.
const TRIES: usize = 3;

pub(super) fn opened() -> Result<String, String> {
    let mut last = String::new();
    for _ in 0..TRIES {
        match once()? {
            None => return Ok("The window was closed and opened again.".to_owned()),
            Some(other) => last = other,
        }
    }
    Err(format!(
        "the window that was opened again is not as it was: {last}"
    ))
}

/// What is different in the window that was opened again.
fn once() -> Result<Option<String>, String> {
    window::update(|state, _| {
        state.send(Msg::CloseDraft);
        state.change(|settings| "none".clone_into(&mut settings.look.motion));
        state.go(Page::Sanctum);
        in_colours(state, "carmilla");
    });
    let never_closed = at_rest()?;
    window::update(|state, tx| {
        state.go(Page::Hunt);
        in_colours(state, "sanguine");
        tx.close_window();
    });
    std::thread::sleep(CLOSED);
    window::update(|state, _| in_colours(state, "carmilla"));
    for page in PAGES {
        window::update(move |state, _| state.go(page));
        std::thread::sleep(CLOSED);
    }
    window::show();
    let until = Instant::now() + LONGEST / 12;
    loop {
        let now = picture()?;
        if same(&now, &never_closed) {
            return Ok(None);
        }
        if Instant::now() > until {
            return Ok(Some(difference(&never_closed, &now)));
        }
        std::thread::sleep(LOOK);
    }
}

fn in_colours(state: &mut State, theme: &'static str) {
    state.change(|settings| theme.clone_into(&mut settings.look.theme));
}

/// The window when nothing in it moves any more.
fn at_rest() -> Result<FramePixels, String> {
    let until = Instant::now() + LONGEST / 2;
    let mut last = picture()?;
    loop {
        std::thread::sleep(LOOK * 3);
        let now = picture()?;
        if same(&now, &last) {
            return Ok(now);
        }
        if Instant::now() > until {
            return Err("the window does not come to rest".to_owned());
        }
        last = now;
    }
}

fn picture() -> Result<FramePixels, String> {
    let (tell, heard) = mpsc::channel();
    window::update(move |_, tx: &mut Tx| {
        tx.capture_frame(
            move |_: &mut State, picture: Result<FramePixels, CaptureError>, _| {
                let _ = tell.send(picture);
            },
        );
    });
    heard
        .recv_timeout(LONGEST / 4)
        .map_err(|_| "the window was not painted again".to_owned())?
        .map_err(|error| format!("the window could not be painted: {error}"))
}

fn same(one: &FramePixels, two: &FramePixels) -> bool {
    (one.width, one.height) == (two.width, two.height) && one.rgba == two.rgba
}

fn difference(one: &FramePixels, two: &FramePixels) -> String {
    if (one.width, one.height) != (two.width, two.height) {
        return format!(
            "{} by {} pixels before, {} by {} now",
            one.width, one.height, two.width, two.height
        );
    }
    let [one, two] = [one, two].map(|picture| picture.rgba.as_chunks::<4>().0);
    let other = one.iter().zip(two).filter(|(one, two)| one != two).count();
    format!("{other} of {} pixels are others", one.len())
}
