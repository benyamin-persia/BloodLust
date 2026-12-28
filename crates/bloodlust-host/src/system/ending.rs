//! Ends that come from outside: a log out, Ctrl+C, a terminal that is closed.

use std::io;

/// Calls `then` once, on a thread of its own, when somebody asks this program to end with a
/// signal. It then has to end by itself. The next signal ends it at once, in case it got stuck.
///
/// Windows has no signals. It tells windows that a session ends, and Rune hands that on. There this
/// program only takes care that it is told before the programs that it started are ended.
pub fn on_end(then: impl FnOnce() + Send + 'static) -> io::Result<()> {
    #[cfg(unix)]
    unix::listen(then)?;
    #[cfg(windows)]
    {
        drop(then);
        windows::end_first()?;
    }
    Ok(())
}

#[cfg(unix)]
mod unix {
    use std::io::{self, Read};
    use std::mem::zeroed;
    use std::os::fd::IntoRawFd;
    use std::os::unix::net::UnixStream;
    use std::ptr::{from_ref, null, null_mut};
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::thread;

    const SIGNALS: [i32; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];

    /// Where the handler writes. It is never closed, because a signal may come at any time.
    static BELL: AtomicI32 = AtomicI32::new(-1);

    pub(super) fn listen(then: impl FnOnce() + Send + 'static) -> io::Result<()> {
        let mut signals = Vec::new();
        for signal in SIGNALS {
            if !is_ignored(signal)? {
                signals.push(signal);
            }
        }
        let taken = signals.clone();
        let (bell, mut ear) = UnixStream::pair()?;
        thread::Builder::new()
            .name("ending".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                if ear.read_exact(&mut [0]).is_ok() {
                    for signal in taken {
                        let _ = handle(signal, libc::SIG_DFL);
                    }
                    then();
                }
            })?;
        BELL.store(bell.into_raw_fd(), Ordering::Release);
        let ring: extern "C" fn(i32) = ring;
        for signal in signals {
            handle(signal, ring as libc::sighandler_t)?;
        }
        Ok(())
    }

    /// Runs in the middle of anything, so it does nothing but write one byte.
    #[expect(unsafe_code, reason = "a signal handler may only call the system")]
    extern "C" fn ring(_: i32) {
        // SAFETY: `write` is allowed in a handler, and the byte lives as long as the call.
        unsafe { libc::write(BELL.load(Ordering::Acquire), from_ref(&1_u8).cast(), 1) };
    }

    /// `nohup` starts programs like this, and they are meant to outlive the terminal.
    #[expect(unsafe_code, reason = "std has no way to ask")]
    fn is_ignored(signal: i32) -> io::Result<bool> {
        // SAFETY: all zeros are a valid value, and the call only writes to it.
        let (asked, now) = unsafe {
            let mut now: libc::sigaction = zeroed();
            (libc::sigaction(signal, null(), &raw mut now), now)
        };
        if asked != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(now.sa_sigaction == libc::SIG_IGN)
    }

    #[expect(unsafe_code, reason = "std has no way to do this")]
    fn handle(signal: i32, handler: libc::sighandler_t) -> io::Result<()> {
        // SAFETY: all zeros are a valid value: an empty mask, and no flags but the one below. The
        // handler is `ring` or one of the system's own.
        let set = unsafe {
            let mut action: libc::sigaction = zeroed();
            action.sa_sigaction = handler;
            // Calls that wait for the network or the disk go on as if nothing had happened.
            action.sa_flags = libc::SA_RESTART;
            libc::sigaction(signal, &raw const action, null_mut())
        };
        if set == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

/// Lets an answer to the command line show up in the terminal that asked. Windows gives a program
/// with windows no terminal, unless it asks for the one of its parent. Elsewhere there is nothing
/// to do.
///
/// Only for a program that answers and ends: on Windows whoever is in a terminal is killed when it
/// is closed, and by a Ctrl+C that is meant for something else.
pub fn use_console() {
    #[cfg(windows)]
    windows::attach();
}

#[cfg(windows)]
mod windows {
    use std::io;

    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
    };
    use windows_sys::Win32::System::Threading::SetProcessShutdownParameters;

    /// Every program has 0x280 unless it says something else, and the high ones end first.
    const FIRST: u32 = 0x300;

    #[expect(unsafe_code, reason = "std has no way to do this")]
    pub(super) fn end_first() -> io::Result<()> {
        // SAFETY: two numbers go in, and nothing else is touched.
        if unsafe { SetProcessShutdownParameters(FIRST, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    #[expect(unsafe_code, reason = "std has no way to do this")]
    pub(super) fn attach() {
        // SAFETY: neither call takes memory of ours. Without a parent that has a console it fails,
        // and then there is nobody to read the answer.
        unsafe {
            let out = GetStdHandle(STD_OUTPUT_HANDLE);
            // One that is there leads to a file or another program.
            if out.is_null() || out == INVALID_HANDLE_VALUE {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
}
