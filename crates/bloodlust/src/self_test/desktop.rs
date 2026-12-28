//! What the program does with the desktop around it, tried for real and put back as it was.
//!
//! A desktop may have no tray or refuse a message, and the program works without them. So that is
//! told, and only what the system promised and did not do is a fault.

use bloodlust_host::{notify, system};

/// A line for each thing. `tray` is whether the window has hung its sign.
pub(super) fn tried(tray: bool) -> Result<Vec<String>, String> {
    let shown = notify::post("BloodLust", "This is a test.", "self-test");
    let told = |good, yes: &str, no: &str| if good { yes } else { no }.to_owned();
    Ok(vec![
        told(tray, "The tray shows the icon.", "There is no tray here."),
        told(
            shown,
            "The system accepted a notification.",
            "The system shows no notifications here.",
        ),
        start_with_system()?,
    ])
}

/// On, and off again. Whoever has it on needs no test, and their computer stays as it is.
fn start_with_system() -> Result<String, String> {
    if system::starts_with_system() {
        return Ok("The start with the system is on, and stays so.".to_owned());
    }
    let off_again = OffAgain;
    let told = match system::start_with_system(true) {
        Ok(false) => "The system does not let programs start with it.".to_owned(),
        Ok(true) if system::starts_with_system() => {
            "The start with the system goes on and off.".to_owned()
        }
        Ok(true) => return Err("the start with the system did not go on".to_owned()),
        Err(problem) => format!("No start with the system here: {problem}."),
    };
    drop(off_again);
    if system::starts_with_system() {
        return Err("the start with the system did not go off again".to_owned());
    }
    Ok(told)
}

/// Turns the start with the system off when it is dropped, whatever has happened by then.
struct OffAgain;

impl Drop for OffAgain {
    fn drop(&mut self) {
        let _ = system::start_with_system(false);
    }
}
