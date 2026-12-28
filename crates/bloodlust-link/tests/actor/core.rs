//! Plays the core for the tests, on every system. Its part is the name that it is started under.

use std::env;
use std::fs::File;
use std::io::{self, Error, Write, stderr, stdin, stdout};
use std::path::Path;
use std::process::exit;
use std::thread::sleep;
use std::time::Duration;

fn main() -> io::Result<()> {
    let own = env::args_os().next().unwrap_or_default();
    let own = Path::new(&own);
    let dir = own.parent().unwrap_or(Path::new("."));
    // Held for as long as this program lives, whatever ends it.
    let life = File::create(dir.join("life"))?;
    life.lock()?;
    let mut heard = File::create(dir.join("heard"))?;
    let mut lines = stdin().lines().map(|line| {
        let line = line?;
        writeln!(heard, "{line}")?;
        Ok::<_, Error>(line)
    });
    match own.file_stem().and_then(|part| part.to_str()) {
        Some("counts") => {
            for (nth, line) in (1..).zip(lines) {
                if line?.contains("quit") {
                    break;
                }
                ready(nth)?;
            }
        }
        Some("dies") => {
            ready(1)?;
            stderr().write_all(b"panic: a\nb\n")?;
            exit(3);
        }
        Some("mute") => {
            close_output();
            sleep(LONG);
        }
        Some("deaf") => {
            ready(1)?;
            sleep(LONG);
        }
        // It has something to close when it is asked to go, and waits for the word that it is done.
        Some("leaves") => {
            for line in lines {
                match line?.as_str() {
                    "\"quit\"" => ready(1)?,
                    "\"resumeAll\"" => break,
                    _ => {}
                }
            }
        }
        // Hears the greeting and one word more.
        Some("brief") => {
            let _ = (lines.next(), lines.next());
        }
        part => return Err(Error::other(format!("there is no part {part:?}"))),
    }
    Ok(())
}

/// Longer than any test waits.
const LONG: Duration = Duration::from_secs(100);

fn ready(version: u32) -> io::Result<()> {
    writeln!(stdout(), "{{\"ready\":{{\"version\":\"{version}\"}}}}")
}

#[cfg(unix)]
fn close_output() {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    #[expect(unsafe_code, reason = "std never closes its own output")]
    // SAFETY: nothing here writes to it after this, and nothing opens a file that could get its
    // number.
    drop(unsafe { OwnedFd::from_raw_fd(stdout().as_raw_fd()) });
}

#[cfg(windows)]
fn close_output() {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    #[expect(unsafe_code, reason = "std never closes its own output")]
    // SAFETY: nothing here writes to it after this, and nothing opens a file that could get its
    // handle.
    drop(unsafe { OwnedHandle::from_raw_handle(stdout().as_raw_handle()) });
}
