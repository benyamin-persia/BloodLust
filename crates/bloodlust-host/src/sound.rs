//! Short sounds, played by what every system has for that.

/// Plays a WAV file from memory and returns at once. Without a way to play it nothing happens: no
/// sound is important enough to say so.
#[cfg(windows)]
#[expect(unsafe_code, reason = "the standard library has no sound")]
pub fn play(wav: &'static [u8]) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

    let flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT;
    // SAFETY: with `SND_MEMORY` the first argument is a WAV file in memory, and it lives for ever.
    unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), flags) };
}

/// Plays a WAV file from memory and returns at once. Without a way to play it nothing happens: no
/// sound is important enough to say so.
#[cfg(unix)]
pub fn play(wav: &'static [u8]) {
    let _ = std::thread::Builder::new()
        .name("sound".into())
        .stack_size(256 * 1024)
        .spawn(move || players::play(wav, players::ALL));
}

#[cfg(unix)]
mod players {
    use std::fs::{self, File};
    use std::io::{self, Write};
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};

    #[cfg(target_os = "macos")]
    pub(super) const ALL: &[&str] = &["/usr/bin/afplay"];
    #[cfg(not(target_os = "macos"))]
    pub(super) const ALL: &[&str] = &["pw-play", "paplay", "aplay"];

    /// Uses the first player that succeeds.
    pub(super) fn play(wav: &[u8], players: &[&str]) {
        let Ok(path) = write(wav) else {
            return;
        };
        let _ = players.iter().find(|player| run(player, &path));
        let _ = fs::remove_file(path);
    }

    /// Players want a file. Nobody else can read it, or have put it there before.
    fn write(wav: &[u8]) -> io::Result<PathBuf> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bloodlust-{}-{count}.wav", std::process::id());
        let path = std::env::temp_dir().join(name);
        let mut options = File::options();
        let mut file = options
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(wav)?;
        Ok(path)
    }

    fn run(player: &str, path: &Path) -> bool {
        let mut command = Command::new(player);
        command
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command.status().is_ok_and(|status| status.success())
    }

    #[cfg(test)]
    mod tests {
        use std::os::unix::fs::PermissionsExt;

        use super::*;

        #[test]
        fn the_first_player_that_works_gets_the_file_and_nothing_is_left() {
            let folder =
                std::env::temp_dir().join(format!("bloodlust-sound-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            let player = |name: &str, end: &str| {
                let path = folder.join(name);
                let out = folder.join("heard");
                let script = format!(
                    "#!/bin/sh\necho \"$1\" >> {0}.path\ncat \"$1\" >> {0}\n{end}\n",
                    out.display()
                );
                fs::write(&path, script).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
                path.to_str().unwrap().to_owned()
            };
            let (bad, good, never) = (
                player("bad", "exit 1"),
                player("good", ""),
                player("never", ""),
            );
            play(b"RIFF", &["/no/such/player", &bad, &good, &never]);
            assert_eq!(fs::read(folder.join("heard")).unwrap(), b"RIFFRIFF");
            let paths = fs::read_to_string(folder.join("heard.path")).unwrap();
            assert!(!Path::new(paths.lines().next().unwrap()).exists());
            fs::remove_dir_all(folder).unwrap();
        }
    }
}
