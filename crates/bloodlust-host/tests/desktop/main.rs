//! What needs a real desktop, and leaves traces on it for a moment. Run it by hand, one part after
//! the other: `cargo test -p bloodlust-host --test desktop -- --ignored --test-threads 1
//! --show-output`. A part that this system cannot show says so, with the reason.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "a test stops where it is, and says what it could not try"
)]

#[cfg(target_os = "macos")]
mod keychain;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::thread::sleep;
use std::time::{Duration, Instant};

use bloodlust_host::awake::Awake;
use bloodlust_host::system::{Folders, start_with_system, starts_with_system};
use bloodlust_host::{Host, notify, sound};
use bloodlust_link::protocol::{HostCall, HostReply};

const PATIENCE: Duration = Duration::from_secs(20);

/// The data folder of a BloodLust that is installed.
fn usual() -> PathBuf {
    Folders::find().unwrap().data
}

fn call(call: HostCall) -> HostReply {
    call_for(&usual(), call)
}

fn call_for(data: &Path, call: HostCall) -> HostReply {
    let host = Host::start(data, |_| ()).unwrap();
    let (sender, reply) = channel();
    host.call(call, move |reply| sender.send(reply).unwrap());
    match reply.recv_timeout(Duration::from_secs(60)) {
        Ok(reply) => reply,
        Err(error) => {
            #[cfg(target_os = "macos")]
            keychain::show_what_it_waits_for(std::process::id());
            panic!("no answer: {error}")
        }
    }
}

/// Whether it becomes so before nobody would wait any longer.
fn soon(so: impl Fn() -> bool) -> bool {
    let until = Instant::now() + PATIENCE;
    while !so() {
        if Instant::now() > until {
            return false;
        }
        sleep(Duration::from_millis(100));
    }
    true
}

fn not_tried(what: &str, why: &str) {
    println!("NOT TRIED: {what}, because {}.", why.trim());
}

#[test]
#[ignore = "puts a file into the trash"]
fn trash_takes_a_file() {
    // Not in the folder for short-lived files: some systems have no trash for that disk.
    throw_away(&std::env::current_dir().unwrap());
}

#[test]
#[ignore = "puts a file into the trash of another disk"]
fn another_disk_has_a_trash_too() {
    match std::env::var_os("BLOODLUST_OTHER_DISK") {
        Some(folder) => throw_away(Path::new(&folder)),
        None => not_tried(
            "the trash of another disk",
            "BLOODLUST_OTHER_DISK names no folder on one",
        ),
    }
}

fn throw_away(folder: &Path) {
    let text = format!("thrown away by test {}", std::process::id());
    let path = folder.join("bloodlust-trash-test");
    fs::write(&path, &text).unwrap();
    let trash = HostCall::Trash {
        path: path.to_str().unwrap().into(),
        length: text.len() as u64,
    };
    assert_eq!(call(trash.clone()), HostReply::Done);
    assert!(!path.exists());
    // It can be brought back, so it lies somewhere.
    match in_trash(folder, &text) {
        Ok(there) => println!("It lies in {}.", there.unwrap().display()),
        Err(why) => not_tried("a look into the trash", &why),
    }
    // Once more: it is where it should be already.
    assert_eq!(call(trash), HostReply::Done);
}

/// Where the file with this text lies in the trash, for one that came from `folder`.
fn in_trash(folder: &Path, text: &str) -> Result<Option<PathBuf>, String> {
    let mut closed = None;
    for place in trashes(folder) {
        let files = match fs::read_dir(&place) {
            Ok(files) => files,
            Err(error) => {
                closed = Some(format!("{} says: {error}", place.display()));
                continue;
            }
        };
        let mut files = files.flatten().map(|file| file.path());
        let same = |path: &PathBuf| fs::read(path).is_ok_and(|own| own == text.as_bytes());
        if let Some(there) = files.find(same) {
            return Ok(Some(there));
        }
    }
    closed.map_or(Ok(None), Err)
}

#[cfg(target_os = "macos")]
fn trashes(_: &Path) -> Vec<PathBuf> {
    vec![std::env::home_dir().unwrap().join(".Trash")]
}

/// Every person has a folder of their own in the one that each disk has.
#[cfg(windows)]
fn trashes(folder: &Path) -> Vec<PathBuf> {
    let disk = folder.ancestors().last().unwrap().join("$Recycle.Bin");
    let people = fs::read_dir(disk).unwrap().flatten();
    people.map(|person| person.path()).collect()
}

/// One at home, and one at the top of each other disk.
#[cfg(not(any(windows, target_os = "macos")))]
fn trashes(folder: &Path) -> Vec<PathBuf> {
    use std::os::unix::fs::MetadataExt;

    let home = std::env::home_dir().unwrap();
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let data = data.unwrap_or_else(|| home.join(".local/share"));
    let person = fs::metadata(&home).unwrap().uid();
    let mut all = vec![data.join("Trash/files")];
    for above in folder.ancestors() {
        all.push(above.join(format!(".Trash-{person}/files")));
    }
    all.retain(|place| place.exists());
    all
}

#[test]
#[ignore = "writes into the keyring of the person"]
fn keyring_keeps_a_password_until_it_is_told_not_to() {
    #[cfg(target_os = "macos")]
    keychain::nobody_is_there();
    let name = "test that may be deleted";
    let recall = || call(HostCall::Recall { name: name.into() });
    for secret in ["geheim ☾", ""] {
        let keep = HostCall::Keep {
            name: name.into(),
            secret: secret.into(),
        };
        assert_eq!(call(keep), HostReply::Done);
        let secret = secret.into();
        assert_eq!(recall(), HostReply::Secret { secret });
    }
}

/// Such as an installed BloodLust and a portable one, which count their sites from 1 both.
#[test]
#[ignore = "writes into the keyring of the person"]
fn each_data_folder_has_passwords_of_its_own() {
    #[cfg(target_os = "macos")]
    keychain::nobody_is_there();
    let folders = [usual(), std::env::temp_dir()];
    let name = "test that may be deleted";
    let keep = |secrets: [&str; 2]| {
        for (folder, secret) in folders.iter().zip(secrets) {
            let keep = HostCall::Keep {
                name: name.into(),
                secret: secret.into(),
            };
            assert_eq!(call_for(folder, keep), HostReply::Done);
        }
    };
    let recall = || {
        folders
            .each_ref()
            .map(|folder| call_for(folder, HostCall::Recall { name: name.into() }))
    };
    let secrets = |secrets: [&str; 2]| {
        secrets.map(|secret| HostReply::Secret {
            secret: secret.into(),
        })
    };
    keep(["geheim", "anders"]);
    assert_eq!(recall(), secrets(["geheim", "anders"]));
    keep(["geheim", ""]);
    assert_eq!(recall(), secrets(["geheim", ""]));
    keep(["", ""]);
}

#[test]
#[ignore = "changes what starts with the system"]
fn start_with_the_system_goes_on_and_off() {
    if cfg!(target_os = "macos") {
        // A test is a bare program. The self-test of the app in its bundle tries it.
        let why = start_with_system(true).unwrap_err();
        return not_tried("the start with the system", &format!("macOS says: {why}"));
    }
    let before = starts_with_system();
    for on in [true, false, before] {
        assert_eq!(start_with_system(on), Ok(on));
        assert_eq!(starts_with_system(), on);
    }
}

#[test]
#[ignore = "keeps the computer awake for a moment"]
fn awake_is_listed_by_the_system() {
    let before = match awake() {
        Ok(count) => count,
        Err(why) => return not_tried("the list of what keeps this computer awake", &why),
    };
    let held = Awake::hold("A test of BloodLust");
    assert!(held.is_some());
    // Some list it once for each thing that it prevents.
    let more = || awake().is_ok_and(|count| count > before);
    assert!(soon(more), "it is not listed");
    drop(held);
    assert!(soon(|| awake() == Ok(before)), "it is still listed");
}

/// How many like ours the system lists.
fn awake() -> Result<usize, String> {
    let (program, arguments, ours) = if cfg!(windows) {
        ("powercfg", ["/requests"].as_slice(), "A test of BloodLust")
    } else if cfg!(target_os = "macos") {
        // The program of the system that does it for us.
        ("pmset", ["-g", "assertions"].as_slice(), "(caffeinate)")
    } else {
        let arguments = ["--list", "--no-pager", "--no-legend"].as_slice();
        ("systemd-inhibit", arguments, "A test of BloodLust")
    };
    let out = Command::new(program).args(arguments).output();
    let out = out.map_err(|error| format!("{program} says: {error}"))?;
    if !out.status.success() {
        let text = [out.stdout, out.stderr].concat();
        return Err(format!(
            "{program} says: {}",
            String::from_utf8_lossy(&text)
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().filter(|line| line.contains(ours)).count())
}

#[test]
#[ignore = "shows a notification"]
fn notification_reaches_the_person() {
    notify::on_click(|id| println!("It was clicked, for {id}."));
    if cfg!(target_os = "macos") {
        // A test is a bare program.
        assert!(!notify::post("BloodLust", "A test.", "7"));
        return not_tried(
            "a notification",
            "macOS takes them only from an app in a bundle",
        );
    }
    // The program is asked for this long after its start, when it knows who shows messages.
    let posted = || notify::post("BloodLust", "A test. Click it.", "7");
    assert!(soon(posted), "the system takes no notifications");
    let listed = || {
        let (sender, all) = channel();
        rune_notify::delivered(move |all| sender.send(all).unwrap());
        let all = all.recv_timeout(PATIENCE).unwrap();
        all.iter().any(|own| own.id == "7")
    };
    assert!(soon(listed), "the system does not list it");
    rune_notify::remove(&["7"]);
    assert!(soon(|| !listed()), "it does not go away");
}

#[test]
#[ignore = "plays a sound"]
fn sound_is_played() {
    // A tone of a quarter of a second, 8 bits, one channel.
    let mut wave =
        b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data"
            .to_vec();
    let tone: Vec<u8> = (0..2000_u32)
        .map(|at| if at / 9 % 2 == 0 { 100 } else { 156 })
        .collect();
    wave.extend(2000_u32.to_le_bytes());
    wave.extend(tone);
    let length = u32::try_from(wave.len() - 8).unwrap();
    wave.splice(4..8, length.to_le_bytes());
    sound::play(wave.leak());
    sleep(Duration::from_secs(2));
    not_tried("whether the sound is heard", "only a person can tell");
}
