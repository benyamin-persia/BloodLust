//! The child process, with a small program in the place of the core.
#![expect(clippy::unwrap_used, reason = "a test stops where it is")]

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bloodlust_link::protocol::{Event, Hello, Msg};
use bloodlust_link::{Core, Output, Voice};

const SOON: Duration = Duration::from_secs(10);

/// The program in `tests/actor`, in a folder of its own, under the name of its part.
struct Actor {
    dir: PathBuf,
    program: PathBuf,
}

impl Actor {
    fn new(part: &str) -> Self {
        // The same disk as the program, so that it only gets another name and is not written.
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("core-{part}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let program = dir.join(format!("{part}{}", std::env::consts::EXE_SUFFIX));
        fs::hard_link(env!("CARGO_BIN_EXE_actor"), &program).unwrap();
        Self { dir, program }
    }

    fn start(&self) -> (Core, Receiver<Output>) {
        let (tell, heard) = channel();
        let core = Core::start(&self.program, hello(), move |output| {
            let _ = tell.send(output);
        });
        (core.unwrap(), heard)
    }

    /// What it has read so far.
    fn heard(&self) -> String {
        fs::read_to_string(self.dir.join("heard")).unwrap()
    }

    /// It holds a lock for as long as it lives, and the system lets go of it afterwards.
    fn lives(&self) -> bool {
        let life = File::open(self.dir.join("life")).unwrap();
        matches!(life.try_lock(), Err(TryLockError::WouldBlock))
    }
}

impl Drop for Actor {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn hello() -> Hello {
    Hello {
        app_version: "1".into(),
        data_dir: "/data".into(),
        download_dir: "/down".into(),
        os: "linux".into(),
        utc_offset: -90,
    }
}

fn ready(version: &str) -> Output {
    Output::Event(Event::Ready {
        version: version.into(),
    })
}

#[test]
fn messages_go_in_and_events_come_out_in_order() {
    let actor = Actor::new("counts");
    let (core, heard) = actor.start();
    for _ in 0..200 {
        core.send(Msg::ResumeAll);
    }
    for n in 1..=201 {
        assert_eq!(heard.recv_timeout(SOON).unwrap(), ready(&n.to_string()));
    }
    drop(core);
    let lines = actor.heard();
    let lines: Vec<&str> = lines.lines().collect();
    assert!(lines[0].starts_with("{\"hello\":{\"appVersion\":\"1\"") && lines[0].contains("-90"));
    assert!(lines[1..201].iter().all(|line| *line == "\"resumeAll\""));
    assert_eq!(lines[201..], ["\"quit\""]);
    assert!(heard.try_recv().is_err(), "leaving on request is no death");
}

#[test]
fn a_death_comes_once_with_its_last_words() {
    let actor = Actor::new("dies");
    let (core, heard) = actor.start();
    assert_eq!(heard.recv_timeout(SOON).unwrap(), ready("1"));
    let Output::Died(death) = heard.recv_timeout(SOON).unwrap() else {
        panic!("no death")
    };
    // `exit status: 3` or `exit code: 3`, as the system calls it.
    assert!(death.status.ends_with(": 3"), "{}", death.status);
    assert_eq!(death.log, ["panic: a", "b"]);
    assert!(heard.recv_timeout(SOON).is_err());
    // Nothing breaks when the window has not noticed yet.
    for _ in 0..10_000 {
        core.send(Msg::ResumeAll);
    }
}

#[test]
fn a_core_that_closes_its_output_is_ended() {
    let actor = Actor::new("mute");
    let (_core, heard) = actor.start();
    assert!(matches!(heard.recv_timeout(SOON).unwrap(), Output::Died(_)));
    assert!(!actor.lives());
}

/// Every message counts, so a core that reads none is of no use, and nobody waits for it.
#[test]
fn a_core_that_does_not_listen_blocks_nobody_and_is_ended() {
    let actor = Actor::new("deaf");
    let (core, heard) = actor.start();
    assert_eq!(heard.recv_timeout(SOON).unwrap(), ready("1"));
    let begin = Instant::now();
    for _ in 0..40_000 {
        core.send(Msg::ResumeAll);
    }
    assert!(actor.lives(), "it may be slow");
    for _ in 0..80_000 {
        core.send(Msg::ResumeAll);
    }
    assert!(begin.elapsed() < Duration::from_secs(2));
    assert!(matches!(heard.recv_timeout(SOON).unwrap(), Output::Died(_)));
    assert!(!actor.lives());
}

/// The core may have files to close when it is asked to go: it orders that, and waits for the word.
#[test]
fn a_core_that_leaves_still_hears_and_is_heard() {
    let actor = Actor::new("leaves");
    let voice: Arc<Mutex<Option<Voice>>> = Arc::default();
    let answer = Arc::clone(&voice);
    let core = Core::start(&actor.program, hello(), move |output| {
        assert_eq!(output, ready("1"));
        answer
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .send(Msg::ResumeAll);
    })
    .unwrap();
    *voice.lock().unwrap() = Some(core.voice());
    let begin = Instant::now();
    drop(core);
    assert!(begin.elapsed() < Duration::from_secs(2));
    assert!(actor.heard().ends_with("\"quit\"\n\"resumeAll\"\n"));
}

/// Whoever reports holds a voice of their own, which must not keep the core alive.
#[test]
fn a_voice_outlives_the_core_and_does_no_harm() {
    let actor = Actor::new("brief");
    let (core, _heard) = actor.start();
    let voice = core.voice();
    let begin = Instant::now();
    drop(core);
    assert!(begin.elapsed() < Duration::from_secs(2));
    assert!(!actor.lives());
    voice.send(Msg::ResumeAll);
}

#[test]
fn a_program_that_is_not_there_is_an_error() {
    let path = std::env::temp_dir().join("bloodlust-no-such-core");
    let error = Core::start(&path, hello(), |_| ()).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}
