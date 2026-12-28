//! The end of a session on Windows: this program is asked while its children still live, so that
//! the core can write down what it knows.
#![cfg(windows)]
#![expect(
    clippy::print_stdout,
    reason = "a child speaks to the test that started it"
)]

use std::process::Command;

use bloodlust_host::system::on_end;
use windows_sys::Win32::System::Threading::GetProcessShutdownParameters;

const CHILD: &str = "BLOODLUST_TEST_SESSION";
const SAID: &str = "ends at ";

/// The higher this is, the earlier Windows ends the program.
#[expect(unsafe_code, reason = "std has no way to ask")]
fn level() -> u32 {
    let (mut level, mut flags) = (0, 0);
    // SAFETY: both places live as long as the call.
    let asked = unsafe { GetProcessShutdownParameters(&raw mut level, &raw mut flags) };
    assert_ne!(asked, 0);
    level
}

/// The other half: a child that does nothing about it, as the core.
#[test]
fn child() {
    if std::env::var_os(CHILD).is_some() {
        println!("{SAID}{}.", level());
    }
}

#[test]
fn windows_asks_this_program_before_its_children() {
    on_end(|| ()).unwrap();
    let this = std::env::current_exe().unwrap();
    let mut child = Command::new(this);
    child
        .args(["--exact", "child", "--nocapture"])
        .env(CHILD, "1");
    let said = String::from_utf8(child.output().unwrap().stdout).unwrap();
    let theirs = said.split(SAID).nth(1).unwrap().split('.').next().unwrap();
    let theirs: u32 = theirs.parse().unwrap();
    let ours = level();
    assert!(ours > theirs, "{ours:#x} and {theirs:#x}");
}
