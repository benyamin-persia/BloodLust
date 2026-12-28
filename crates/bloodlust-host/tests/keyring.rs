//! A keyring may ask the person, who may be away from the computer. Everything else goes on.
#![cfg(target_os = "linux")]

use std::env;
use std::os::unix::net::UnixListener;
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use bloodlust_host::Host;
use bloodlust_link::protocol::{HostCall, HostReply};

const PART: &str = "BLOODLUST_KEYRING_PART";
/// More than there are threads for work that waits.
const PASSWORDS: usize = 40;

/// In a program of its own, whose keyring lies behind a bus that takes calls and never answers.
#[test]
#[ignore = "is a part of the test below"]
fn child() {
    if env::var_os(PART).is_none() {
        return;
    }
    let host = Host::start(&env::temp_dir(), |_| ()).unwrap();
    let (sender, passwords) = channel();
    for at in 0..PASSWORDS {
        let sender = sender.clone();
        let name = format!("download/{at}");
        host.call(HostCall::Recall { name }, move |_| {
            // The test may be over.
            let _ = sender.send(());
        });
    }
    let (sender, disk) = channel();
    let folder = env::temp_dir().to_str().unwrap().to_owned();
    host.call(HostCall::Space { folder }, move |reply| {
        sender.send(reply).unwrap();
    });
    let reply = disk.recv_timeout(Duration::from_secs(2));
    assert!(matches!(reply, Ok(HostReply::Space { .. })), "{reply:?}");
    assert!(passwords.try_recv().is_err(), "the keyring did answer");

    let begun = Instant::now();
    drop(host);
    let took = begun.elapsed();
    assert!(took < Duration::from_secs(1), "leaving took {took:?}");
}

#[test]
fn a_keyring_that_does_not_answer_holds_nothing_up() {
    let bus = env::temp_dir().join(format!("bloodlust-bus-{}", std::process::id()));
    let listener = UnixListener::bind(&bus).unwrap();
    let out = Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact", "child", "--nocapture"])
        .env(PART, "1")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", bus.display()),
        )
        .output()
        .unwrap();
    std::fs::remove_file(&bus).unwrap();
    let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
    assert!(out.status.success(), "{text}");
    listener.set_nonblocking(true).unwrap();
    assert!(listener.accept().is_ok(), "nobody asked the keyring");
}
