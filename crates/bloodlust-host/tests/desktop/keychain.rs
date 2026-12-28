//! What only macOS does with passwords: it gives one to the program that wrote it, and asks the
//! person about every other program. It knows ours by its signature, and that is a new one with each
//! version, because there is no certificate behind it.
#![expect(
    unsafe_code,
    reason = "the standard library does not know the keychain"
)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread::sleep;
use std::time::Duration;

use bloodlust_host::Host;
use bloodlust_link::protocol::{HostCall, HostReply};

use crate::{call, not_tried, usual};

/// What the program that `child` is in shall do.
const PART: &str = "BLOODLUST_KEYCHAIN_PART";
const NAME: &str = "test of an update that may be deleted";
const SECRET: &str = "geheim";

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecKeychainSetUserInteractionAllowed(state: u8) -> i32;
}

/// From now on macOS refuses this program where it would ask the person.
pub(crate) fn nobody_is_there() {
    // SAFETY: it takes a flag, and may be called at any time.
    assert_eq!(unsafe { SecKeychainSetUserInteractionAllowed(0) }, 0);
}

/// Where each thread of a program stands.
pub(crate) fn show_what_it_waits_for(program: u32) {
    let sample = Command::new("/usr/bin/sample")
        .args([&program.to_string(), "1", "-mayDie"])
        .output();
    match sample {
        Ok(sample) => println!("{}", String::from_utf8_lossy(&sample.stdout)),
        Err(error) => println!("sample says: {error}"),
    }
}

fn keep(secret: &str) -> HostReply {
    call(HostCall::Keep {
        name: NAME.into(),
        secret: secret.into(),
    })
}

fn recall() -> HostCall {
    HostCall::Recall { name: NAME.into() }
}

#[test]
#[ignore = "is a part of the tests below"]
fn child() {
    let Ok(part) = env::var(PART) else {
        return;
    };
    if part == "leave" {
        let host = Host::start(&usual(), |_| ()).unwrap();
        let (sender, reply) = channel();
        host.call(recall(), move |reply| drop(sender.send(reply)));
        let early = reply.recv_timeout(Duration::from_secs(3));
        assert!(early.is_err(), "nobody was asked: {early:?}");
        return;
    }
    nobody_is_there();
    match part.as_str() {
        "keep" => assert_eq!(keep(SECRET), HostReply::Done),
        "forget" => assert_eq!(keep(""), HostReply::Done),
        _ => println!("\nANSWER {:?}", call(recall())),
    }
}

fn run(program: &Path, part: &str) -> Command {
    let mut command = Command::new(program);
    command
        .args(["--ignored", "--exact", "keychain::child", "--nocapture"])
        .env(PART, part);
    command
}

/// This program under another name, which can get another signature.
struct Program(PathBuf);

impl Program {
    fn new() -> Self {
        let program = env::temp_dir().join(format!("bloodlust-keychain-{}", std::process::id()));
        fs::copy(env::current_exe().unwrap(), &program).unwrap();
        Self(program)
    }

    /// The first signature or another one, as after an update.
    fn sign(&self, first: bool) {
        let mut codesign = Command::new("/usr/bin/codesign");
        codesign.args(["--force", "--sign", "-", "--identifier", "bloodlust-test"]);
        if !first {
            codesign.args(["--options", "runtime"]);
        }
        assert!(codesign.arg(&self.0).status().unwrap().success());
    }

    /// How macOS calls the program with the signature that it has now.
    fn known_as(&self) -> String {
        let shown = Command::new("/usr/bin/codesign")
            .args(["--display", "--verbose=3"])
            .arg(&self.0)
            .output()
            .unwrap();
        let shown = String::from_utf8(shown.stderr).unwrap();
        let hash = shown.lines().find_map(|line| line.strip_prefix("CDHash="));
        format!("cdhash:{}", hash.unwrap())
    }

    fn part(&self, part: &str) -> String {
        let out = run(&self.0, part).output().unwrap();
        let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
        assert!(out.status.success(), "{part}: {text}");
        text
    }

    /// Whether it gets the password, and what it was told.
    fn recall(&self) -> (bool, String) {
        let text = self.part("recall");
        let answer = text.lines().find(|line| line.contains("ANSWER")).unwrap();
        (answer.contains(&format!("{SECRET:?}")), answer.to_owned())
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// An own keychain without a password, for what must not happen in that of a person.
fn own_keychain(what: &str) -> Option<String> {
    let keychain = env::var("BLOODLUST_OWN_KEYCHAIN").ok();
    if keychain.is_none() {
        let why = "BLOODLUST_OWN_KEYCHAIN names no keychain with an empty password";
        not_tried(what, why);
    }
    keychain
}

fn security(arguments: &[&str]) -> bool {
    let mut security = Command::new("/usr/bin/security");
    let security = security.args(arguments).stdout(Stdio::null());
    security.status().unwrap().success()
}

#[test]
#[ignore = "writes into the keyring of the person"]
fn another_signature_gets_no_password_and_costs_none() {
    let program = Program::new();
    program.sign(true);
    program.part("keep");
    let (has_it, answer) = program.recall();
    assert!(has_it, "after a new start: {answer}");
    program.sign(false);
    let (has_it, answer) = program.recall();
    assert!(
        !has_it,
        "macOS does not ask any more, so why do we: {answer}"
    );
    program.sign(true);
    let (has_it, answer) = program.recall();
    assert!(has_it, "after the refusal: {answer}");
    program.part("forget");
}

/// The person has allowed it once. From then on the passwords belong to the new version.
#[test]
#[ignore = "writes into a keychain of its own"]
fn after_an_update_one_yes_is_enough() {
    let Some(keychain) = own_keychain("an update that the person allows") else {
        return;
    };
    let program = Program::new();
    program.sign(true);
    let passwords = format!("{{{NAME:?}:{SECRET:?}}}");
    let old = ["-s", "BloodLust", "-a", "0.9.0"];
    let add = ["add-generic-password", "-A", "-w", &passwords];
    assert!(security(&[add.as_slice(), &old, &[&keychain]].concat()));
    // In place of the person.
    let allow = ["set-generic-password-partition-list", "-k", "", "-S"];
    let known_as = program.known_as();
    assert!(security(
        &[allow.as_slice(), &[&known_as], &old, &[&keychain]].concat()
    ));

    let (has_it, answer) = program.recall();
    if !has_it {
        let delete = ["delete-generic-password"];
        assert!(security(&[delete.as_slice(), &old, &[&keychain]].concat()));
        return not_tried("an update that the person allows", &answer);
    }
    let find = ["find-generic-password"];
    let still_there = security(&[find.as_slice(), &old, &[&keychain]].concat());
    assert!(!still_there, "the entry of the old version is still there");
    let (has_it, answer) = program.recall();
    assert!(has_it, "after the next start: {answer}");
    // Only for the new version, although everybody could read the old entry.
    program.sign(false);
    let (has_it, answer) = program.recall();
    assert!(!has_it, "for another program: {answer}");
    program.sign(true);
    program.part("forget");
}

/// Somebody quits while macOS still asks. The window of macOS may stay, but we must not.
#[test]
#[ignore = "locks a keychain"]
fn leaving_does_not_wait_for_the_question() {
    let Some(keychain) = own_keychain("leaving while macOS asks") else {
        return;
    };
    assert_eq!(keep(SECRET), HostReply::Done);
    assert!(security(&["lock-keychain", &keychain]));
    let mut child = run(&env::current_exe().unwrap(), "leave")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    // It waits three seconds for an answer, and then it leaves.
    sleep(Duration::from_secs(3));
    let mut end = None;
    let left = (0..200).any(|_| {
        sleep(Duration::from_millis(100));
        end = child.try_wait().unwrap();
        end.is_some()
    });
    if !left {
        show_what_it_waits_for(child.id());
        child.kill().unwrap();
        child.wait().unwrap();
    }
    assert!(security(&["unlock-keychain", "-p", "", &keychain]));
    assert_eq!(keep(""), HostReply::Done);
    assert!(left, "it is still there");
    assert!(end.unwrap().success(), "it did not come so far");
}
