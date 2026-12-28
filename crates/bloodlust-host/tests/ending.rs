//! Signals are for a whole program, so this one starts itself once more to get them.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a test stops where it is, and speaks to its other half"
)]

use std::io::{BufRead, BufReader, Lines, Write, stdin};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, ChildStdout, Command, Stdio};

use bloodlust_host::system::on_end;

const CHILD: &str = "BLOODLUST_TEST_ENDING";

/// The other half: says when it listens and when it was asked to end, and answers every line. It
/// ends with the test that started it.
#[test]
fn listener() {
    if std::env::var_os(CHILD).is_some() {
        on_end(|| println!("asked")).unwrap();
        println!("listens");
        for _ in stdin().lines() {
            println!("lives");
        }
    }
}

fn start(program: &str, more: &[&str]) -> (Child, Lines<BufReader<ChildStdout>>) {
    let mut child = Command::new(program)
        .args(more)
        .args(["--exact", "listener", "--nocapture"])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    wait(&mut lines, "listens");
    (child, lines)
}

fn wait(lines: &mut Lines<BufReader<ChildStdout>>, word: &str) {
    assert!(lines.any(|line| line.unwrap().ends_with(word)), "{word}");
}

fn signal(child: &Child, name: &str) {
    let mut kill = Command::new("kill");
    let sent = kill.args(["-s", name, &child.id().to_string()]).status();
    assert!(sent.unwrap().success());
}

fn lives(child: &mut Child, lines: &mut Lines<BufReader<ChildStdout>>) {
    writeln!(child.stdin.as_mut().unwrap()).unwrap();
    wait(lines, "lives");
}

#[test]
fn the_first_signal_asks_and_the_second_ends() {
    let this = std::env::current_exe().unwrap();
    for name in ["TERM", "INT", "HUP"] {
        let (mut child, mut lines) = start(this.to_str().unwrap(), &[]);
        signal(&child, name);
        wait(&mut lines, "asked");
        lives(&mut child, &mut lines);
        signal(&child, "TERM");
        assert_eq!(child.wait().unwrap().signal(), Some(15), "after {name}");
    }
}

#[test]
fn a_program_that_shall_outlive_its_terminal_does() {
    let this = std::env::current_exe().unwrap();
    let (mut child, mut lines) = start("nohup", &[this.to_str().unwrap()]);
    signal(&child, "HUP");
    lives(&mut child, &mut lines);
    signal(&child, "TERM");
    wait(&mut lines, "asked");
    lives(&mut child, &mut lines);
    // Also not while it ends.
    signal(&child, "HUP");
    lives(&mut child, &mut lines);
    signal(&child, "TERM");
    assert_eq!(child.wait().unwrap().signal(), Some(15));
}
