//! Keeps the computer from falling asleep while there is work. The screen may still turn off.

/// The computer stays awake until this is dropped, as far as its system lets us ask for that.
#[derive(Debug)]
pub struct Awake {
    _held: system::Held,
}

impl Awake {
    /// Returns at once. `why` is shown by systems that list what keeps them awake. `None` when
    /// there is no way to ask.
    pub fn hold(why: &str) -> Option<Self> {
        system::hold(why).map(|held| Self { _held: held })
    }
}

/// Desktops have three ways to ask, and each desktop listens to some of them, so all are used.
/// Each lasts for as long as the connection to the bus or the file that was given.
#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use std::os::fd::OwnedFd;
    use std::sync::mpsc::{Sender, channel};
    use std::thread;
    use std::time::Duration;

    use rune_dbus::Connection;

    use crate::system::APP_ID;

    /// A desktop that does not answer must not hold the thread for ever.
    const PATIENCE: Duration = Duration::from_secs(5);

    /// The thread that holds the connections lets go when this is dropped.
    pub(super) type Held = Sender<()>;

    pub(super) fn hold(why: &str) -> Option<Held> {
        let (held, let_go) = channel();
        let why = why.to_owned();
        let begin = move || {
            let login = Connection::system_timeout(PATIENCE).ok();
            // Only against falling asleep by itself: a person who sends it to sleep means it.
            let login: Option<OwnedFd> = login.and_then(|bus| {
                bus.call(
                    Some("org.freedesktop.login1"),
                    "/org/freedesktop/login1",
                    Some("org.freedesktop.login1.Manager"),
                    "Inhibit",
                    &("idle", "BloodLust", why.as_str(), "block"),
                    PATIENCE,
                )
                .ok()
            });
            let session = Connection::session_timeout(PATIENCE).ok();
            if let Some(bus) = &session {
                // Who does not know the call answers with an error, and that is fine.
                let _: Result<u32, _> = bus.call(
                    Some("org.gnome.SessionManager"),
                    "/org/gnome/SessionManager",
                    Some("org.gnome.SessionManager"),
                    "Inhibit",
                    // No window, and 4 for "no suspend".
                    &(APP_ID, 0_u32, why.as_str(), 4_u32),
                    PATIENCE,
                );
                let _: Result<u32, _> = bus.call(
                    Some("org.freedesktop.PowerManagement.Inhibit"),
                    "/org/freedesktop/PowerManagement/Inhibit",
                    Some("org.freedesktop.PowerManagement.Inhibit"),
                    "Inhibit",
                    &("BloodLust", why.as_str()),
                    PATIENCE,
                );
            }
            // Nothing is ever sent: this ends when the other side is dropped.
            let _ = let_go.recv();
            drop((login, session));
        };
        thread::Builder::new()
            .name("awake".into())
            .stack_size(256 * 1024)
            .spawn(begin)
            .ok()?;
        Some(held)
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::process::{Child, Command, Stdio};

    /// The program that comes with the system for this. It also ends by itself if we crash.
    #[derive(Debug)]
    pub(super) struct Held(Child);

    pub(super) fn hold(_: &str) -> Option<Held> {
        let ourselves = std::process::id().to_string();
        Command::new("/usr/bin/caffeinate")
            .args(["-i", "-w", &ourselves])
            .stdin(Stdio::null())
            .spawn()
            .ok()
            .map(Held)
    }

    impl Drop for Held {
        fn drop(&mut self) {
            // It can only fail when the program is gone already.
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the standard library does not know power requests"
)]
mod system {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Power::{
        PowerCreateRequest, PowerRequestExecutionRequired, PowerRequestSystemRequired,
        PowerSetRequest,
    };
    use windows_sys::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
    use windows_sys::Win32::System::Threading::{
        POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
    };

    /// Closing the request ends it.
    pub(super) type Held = OwnedHandle;

    pub(super) fn hold(why: &str) -> Option<Held> {
        let mut why: Vec<u16> = why.encode_utf16().chain([0]).collect();
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: why.as_mut_ptr(),
            },
        };
        // SAFETY: the context and its text live until the call is over, and Windows copies them.
        let request = unsafe { PowerCreateRequest(&raw const context) };
        if request.is_null() || request == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: the handle is new and nobody else has it.
        let request = unsafe { OwnedHandle::from_raw_handle(request) };
        // SAFETY: the handle is a power request that is open.
        let set = unsafe { PowerSetRequest(request.as_raw_handle(), PowerRequestSystemRequired) };
        // Laptops that only ever doze stop programs all the same, unless they ask for this too.
        // SAFETY: as above. Older systems do not know it, and the first request holds there.
        unsafe { PowerSetRequest(request.as_raw_handle(), PowerRequestExecutionRequired) };
        (set != 0).then_some(request)
    }
}
