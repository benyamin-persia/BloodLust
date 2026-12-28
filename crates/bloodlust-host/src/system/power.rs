//! Leaves the computer, when everything is done.

use bloodlust_link::protocol::{After, TroubleKind};

use crate::trouble::{Result, trouble};

pub(super) fn leave(after: After) -> Result<()> {
    match after {
        After::Nothing => Ok(()),
        After::Quit => Err(trouble(
            TroubleKind::Unable,
            "only the window closes itself",
        )),
        After::Sleep => system::sleep(),
        After::ShutDown => system::shut_down(),
    }
}

/// Runs the first of these that is there and succeeds.
fn run(commands: &[&[&str]]) -> Result<()> {
    let mut last = trouble(TroubleKind::Unable, "this system has no way to do it");
    for command in commands {
        let [program, arguments @ ..] = command else {
            continue;
        };
        match std::process::Command::new(program).args(arguments).output() {
            Ok(output) if output.status.success() => return Ok(()),
            Ok(output) => {
                last = trouble(
                    TroubleKind::Unable,
                    String::from_utf8_lossy(&output.stderr).trim(),
                );
            }
            Err(_) => {}
        }
    }
    Err(last)
}

#[cfg(target_os = "macos")]
mod system {
    use super::{Result, run};

    pub(super) fn sleep() -> Result<()> {
        run(&[&["/usr/bin/pmset", "sleepnow"]])
    }

    /// Asks as the menu does, so that open documents are not lost.
    pub(super) fn shut_down() -> Result<()> {
        let ask = "tell application \"System Events\" to shut down";
        run(&[&["/usr/bin/osascript", "-e", ask]])
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use super::{Result, run};

    pub(super) fn sleep() -> Result<()> {
        run(&[&["systemctl", "suspend"], &["loginctl", "suspend"]])
    }

    pub(super) fn shut_down() -> Result<()> {
        run(&[&["systemctl", "poweroff"], &["loginctl", "poweroff"]])
    }
}

#[cfg(windows)]
mod system {
    use windows_sys::Win32::System::Power::SetSuspendState;

    use bloodlust_link::protocol::TroubleKind;

    use super::{Result, run};
    use crate::trouble::trouble;

    #[expect(unsafe_code, reason = "Windows has no program that does only this")]
    pub(super) fn sleep() -> Result<()> {
        // SAFETY: the call takes three plain answers: no hibernation, no force, wake as usual.
        if unsafe { SetSuspendState(false, false, false) } {
            Ok(())
        } else {
            let error = std::io::Error::last_os_error();
            Err(trouble(TroubleKind::Unable, error))
        }
    }

    /// By its full path, so that no other program can answer. Windows shows it for a moment, and
    /// other programs may ask to save.
    pub(super) fn shut_down() -> Result<()> {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        run(&[&[&format!(r"{root}\System32\shutdown.exe"), "/s", "/t", "0"]])
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_first_way_that_works_is_taken() {
        run(&[
            &["/no/such/program"],
            &["false"],
            &["true"],
            &["/no/such/other"],
        ])
        .unwrap();
        let error = run(&[&["sh", "-c", "echo no >&2; exit 1"], &["/no/such/program"]]);
        assert_eq!(error, Err(trouble(TroubleKind::Unable, "no")));
        assert_eq!(leave(After::Quit).unwrap_err().kind, TroubleKind::Unable);
    }
}
