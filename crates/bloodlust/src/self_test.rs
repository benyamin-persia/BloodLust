//! `bloodlust --self-test`: does the installed program work here? The real window code starts the
//! real core, takes a link through the dialog, downloads the file from a small server of its own
//! and compares every byte. It needs no display and leaves nothing behind.
//! `bloodlust --self-test window` does the same in a real window, tries what the desktop has for a
//! program, closes the window and opens it again, and ends as a person would.

mod again;
mod desktop;
mod server;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use bloodlust_host::door::claim;
use bloodlust_host::system::Folders;
use bloodlust_link::protocol::{Fault, Start, Status, Via};
use rune::{CaptureError, Env, FramePixels, Tx, WindowPlacement};

use crate::app::{Page, State};
use crate::{SIZE, app, start, window};
use server::Server;

/// Longer than the slowest start that was seen, and short enough to wait for.
const LONGEST: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_millis(20);
/// Seldom enough for a window that is painted without a graphics card.
const LOOK: Duration = Duration::from_millis(100);
/// Longer than any change of the window takes, so that the picture shows it as it stays.
const CHANGE: Duration = Duration::from_secs(1);
/// So many frames have to be painted in it, or it was over before a slow window came to show any
/// of it. One that has nothing to paint is still as well, which five times as long tells.
const PAINTED: u32 = 3;
/// Where to put a picture of the window at the end.
const PICTURE: &str = "BLOODLUST_PICTURE";

pub(crate) fn run(in_window: bool) -> ExitCode {
    let mut trial = match Trial::new() {
        Ok(trial) => trial,
        Err(problem) => return told(Err(problem)),
    };
    start::with_folders(trial.folders(), in_window);
    if in_window {
        return in_a_window(trial);
    }
    let result = without_a_display(&mut trial);
    drop(trial);
    told(result)
}

fn told(result: Result<String, String>) -> ExitCode {
    match result {
        Ok(words) => start::say(&words),
        Err(problem) => start::fail(&format!("BloodLust does not work here: {problem}")),
    }
}

/// Ends the process, from any thread.
fn leave(result: Result<String, String>) -> ! {
    let failed = result.is_err();
    let _ = told(result);
    std::process::exit(i32::from(failed))
}

/// The way of one file through the program. It goes on by one step whenever it is asked to.
struct Trial {
    server: Server,
    home: PathBuf,
    step: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Until the core has said what there is.
    Start,
    /// Until the dialog has the link, and the server has said how large the file is.
    Dialog,
    Download,
    /// Until everything has come to its place: since when, and how many frames there were by then.
    Rest(Instant, u32),
    /// Until the picture of the window has come.
    Picture,
    /// Until another start of the program has handed its link to this one.
    Link,
    /// All that the window has a part in.
    Done,
}

impl Trial {
    fn new() -> Result<Self, String> {
        let home = std::env::temp_dir().join(format!("bloodlust-self-test-{}", std::process::id()));
        let server = Server::start().map_err(|error| format!("no local server: {error}"))?;
        // From here on the folder goes again, whatever happens.
        let own = Self {
            server,
            home,
            step: Step::Start,
        };
        let Folders { data, downloads } = own.folders();
        for folder in [data, downloads] {
            std::fs::create_dir_all(&folder)
                .map_err(|error| format!("{} cannot be made: {error}", folder.display()))?;
        }
        Ok(own)
    }

    fn folders(&self) -> Folders {
        Folders {
            data: self.home.join("data"),
            downloads: self.home.join("downloads"),
        }
    }

    /// Whether the file is there now, and right. It says so once.
    fn go(&mut self, state: &mut State) -> Result<bool, String> {
        if let Some(dead) = &state.dead {
            return Err(format!("{} {}", dead.message, dead.detail));
        }
        match self.step {
            Step::Start => {
                if state.core.settings.is_some() {
                    state.begin();
                    state.offer(Via::Window, self.server.url());
                    self.step = Step::Dialog;
                }
            }
            Step::Dialog => {
                let items = || state.core.draft.iter().flat_map(|draft| &draft.items);
                if let Some(fault) = items().find_map(|item| item.fault.as_ref()) {
                    return Err(said(fault));
                }
                let known = items().any(|item| item.size == Some(server::SIZE));
                if state.form.is_some() && known && state.can_accept() {
                    state.accept(Start::Now);
                    self.step = Step::Download;
                }
            }
            Step::Download => {
                let Some(own) = state.core.downloads.values().next() else {
                    return Ok(false);
                };
                if let Some(fault) = own.fault.as_ref().filter(|_| own.status == Status::Failed) {
                    return Err(said(fault));
                }
                if own.status == Status::Finished {
                    check(&Path::new(&own.folder).join(&own.name))?;
                    self.step = Step::Rest(Instant::now(), FRAMES.load(Ordering::Relaxed));
                    return Ok(true);
                }
            }
            Step::Rest(..) | Step::Picture | Step::Link | Step::Done => {}
        }
        Ok(false)
    }

    /// Whether nothing in the window moves any more.
    fn rests(&self) -> bool {
        let Step::Rest(since, before) = self.step else {
            return false;
        };
        let painted = FRAMES.load(Ordering::Relaxed).wrapping_sub(before);
        let waited = since.elapsed();
        waited >= CHANGE && painted >= PAINTED || waited >= CHANGE * 5
    }

    fn late(&self) -> String {
        let waited = LONGEST.as_secs();
        let frames = FRAMES.load(Ordering::Relaxed);
        format!(
            "not done after {waited} s, at the step {:?}, with {frames} frames painted",
            self.step
        )
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn said(fault: &Fault) -> String {
    format!("{} {} {}", fault.title, fault.hint, fault.detail)
}

/// Whether the file is what the server has.
fn check(path: &Path) -> Result<(), String> {
    let there = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if there == server::part(0..server::SIZE) {
        Ok(())
    } else {
        Err(format!(
            "the file came out wrong, with {} bytes",
            there.len()
        ))
    }
}

fn works() -> String {
    concat!("BloodLust ", env!("CARGO_PKG_VERSION"), " works here.").to_owned()
}

fn without_a_display(trial: &mut Trial) -> Result<String, String> {
    let mut window = app(State::poll).headless_runtime(SIZE, Env::new(false, 1.0));
    let until = Instant::now() + LONGEST;
    loop {
        window.frame(STEP.as_secs_f64());
        if trial.go(&mut window.state)? {
            break;
        }
        if Instant::now() > until {
            return Err(trial.late());
        }
        std::thread::sleep(STEP);
    }
    for page in Page::ALL {
        window.update(|state, _| state.go(page));
        window.frame(STEP.as_secs_f64());
        if window.find(page.key()).is_none() {
            return Err(format!("{page:?} was not drawn"));
        }
    }
    // The core closes its files before their folder goes.
    drop(window.state.bridge.take());
    Ok(works())
}

/// What the test in the window has come to, for the end of the process.
static RESULT: OnceLock<Result<String, String>> = OnceLock::new();
static TRIAL: Mutex<Option<Trial>> = Mutex::new(None);
/// How many frames were painted, for whoever wonders why there is no picture.
static FRAMES: AtomicU32 = AtomicU32::new(0);

fn trial() -> MutexGuard<'static, Option<Trial>> {
    TRIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn in_a_window(own: Trial) -> ExitCode {
    let data = own.folders().data;
    // As every start does, or the next one would not know of this one.
    let hold = claim(&data);
    window::keep(&data, &place());
    trial().replace(own);
    // Rune ends the process after this.
    rune::fast_exit(|| {
        drop(trial().take());
        let result = RESULT.get().cloned();
        let result = result.unwrap_or_else(|| Err("the window was closed too early".to_owned()));
        leave(result);
    });
    std::thread::spawn(|| {
        let _ = RESULT.set(from_outside());
        // As the system does it. The process ends in there.
        window::ask_to_quit();
        std::thread::sleep(LONGEST / 6);
        let before = RESULT.get().map(|result| match result {
            Ok(words) | Err(words) => words.as_str(),
        });
        let before = before.unwrap_or_default();
        leave(Err(format!(
            "the window did not close in time. Before that: {before}"
        )));
    });
    let app = app(State::poll).on_frame_drawn(|_| {
        FRAMES.fetch_add(1, Ordering::Relaxed);
    });
    window::known(window::place(app, &data)).run();
    drop(hold);
    ExitCode::FAILURE
}

/// Where the window was "the last time": no size that it has by itself.
fn place() -> WindowPlacement {
    WindowPlacement {
        position: (60, 60),
        content_position: (60, 60),
        content_size: (1100, 720),
        scale: 1.0,
        ..WindowPlacement::default()
    }
}

/// The trial, seen from a thread of its own while the window lives.
fn from_outside() -> Result<String, String> {
    until(Step::Link)?;
    let mut told = vec!["The window was painted.".to_owned()];
    let size = window::size().ok_or("the window has no place on the desktop")?;
    // The desktop has the last word, and some give a window what they want.
    told.push(if size == place().content_size {
        "The window came back as large as it was.".to_owned()
    } else {
        format!(
            "The desktop gave the window {} by {} pixels.",
            size.0, size.1
        )
    });
    hand_over()?;
    until(Step::Done)?;
    told.push("Another start handed its link to this window.".to_owned());
    told.push(again::opened()?);
    let (tell, heard) = std::sync::mpsc::channel();
    window::update(move |state, _| {
        let _ = tell.send(state.desk.tray.is_some());
    });
    let tray = heard
        .recv_timeout(LONGEST)
        .map_err(|_| "the window did not answer in time")?;
    told.extend(desktop::tried(tray)?);
    told.push(works());
    Ok(told.join("\n"))
}

/// Asks the window again and again whether it has come to `step`.
fn until(step: Step) -> Result<(), String> {
    let until = Instant::now() + LONGEST;
    loop {
        window::update(look_in);
        std::thread::sleep(LOOK);
        let own = trial();
        let own = own.as_ref().ok_or("the window was closed too early")?;
        if let Some(problem) = FAULT.get() {
            return Err(problem.clone());
        }
        if own.step == step {
            return Ok(());
        }
        if Instant::now() > until {
            return Err(own.late());
        }
    }
}

/// What went wrong in the window.
static FAULT: OnceLock<String> = OnceLock::new();

/// Starts the program once more with an address of ours, as a browser does.
fn hand_over() -> Result<(), String> {
    let (address, data) = {
        let own = trial();
        let own = own.as_ref().ok_or("the window was closed too early")?;
        let link = own.server.url().replace(':', "%3A").replace('/', "%2F");
        (format!("bloodlust:add?url={link}"), own.folders().data)
    };
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut other = Command::new(exe)
        .arg(address)
        .env(Folders::DATA, data)
        .spawn()
        .map_err(|error| format!("the program did not start again: {error}"))?;
    let until = Instant::now() + LONGEST / 2;
    while Instant::now() < until {
        match other.try_wait() {
            Ok(None) => std::thread::sleep(STEP),
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(format!(
                    "another start did not hand over its link: {status}"
                ));
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    let _ = other.kill();
    Err("another start did not find this one".to_owned())
}

/// One step in the window. What counts is what was painted, so there is a picture of it.
fn look_in(state: &mut State, tx: &mut Tx) {
    let mut own = trial();
    let Some(own) = own.as_mut() else {
        return;
    };
    match own.go(state) {
        Ok(false) if own.step == Step::Link && state.form.is_some() => own.step = Step::Done,
        Ok(false) if own.rests() => {
            // Once: a picture may take longer than it is until the next look.
            own.step = Step::Picture;
            tx.capture_frame(|_: &mut State, picture, _| match seen(picture) {
                Ok(()) => {
                    if let Some(own) = trial().as_mut() {
                        own.step = Step::Link;
                    }
                }
                Err(problem) => {
                    let _ = FAULT.set(problem);
                }
            });
        }
        Ok(_) => {}
        Err(problem) => {
            let _ = FAULT.set(problem);
        }
    }
}

/// Whether there is something to see, and the picture for whoever wants it.
fn seen(picture: Result<FramePixels, CaptureError>) -> Result<(), String> {
    let picture = picture.map_err(|error| format!("the window could not be painted: {error}"))?;
    if let Some(path) = std::env::var_os(PICTURE) {
        let png = picture
            .to_png()
            .ok_or("the picture of the window is empty")?;
        std::fs::write(&path, png)
            .map_err(|error| format!("{}: {error}", Path::new(&path).display()))?;
    }
    let mut dots = picture.rgba.as_chunks::<4>().0.iter();
    let first = dots.next();
    if dots.all(|dot| Some(dot) == first) {
        return Err("the window stayed empty".to_owned());
    }
    Ok(())
}
