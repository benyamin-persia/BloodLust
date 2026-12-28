//! Where the core keeps its files, and where downloads go.

use std::env;
use std::path::{Path, PathBuf};

/// Both can be set from outside, by [`Folders::DATA`] and [`Folders::DOWNLOADS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    pub data: PathBuf,
    pub downloads: PathBuf,
}

impl Folders {
    pub const DATA: &str = "BLOODLUST_DATA_DIR";
    pub const DOWNLOADS: &str = "BLOODLUST_DOWNLOAD_DIR";

    /// Looks at what the person and the system have set.
    pub fn find() -> Result<Self, String> {
        let data = absolute(Self::DATA)
            .or_else(Self::usual)
            .ok_or("BloodLust cannot find your home folder, so it has no place for its files.")?;
        let downloads = absolute(Self::DOWNLOADS)
            .or_else(|| download_dir(home().as_deref()))
            .unwrap_or_else(|| data.clone());
        Ok(Self { data, downloads })
    }

    /// Where the core keeps its files when nobody has set anything.
    pub(super) fn usual() -> Option<PathBuf> {
        Some(data_dir(home().as_deref())?.join("BloodLust"))
    }
}

/// The same folder has the same path here, however people came to it.
pub(super) fn real(folder: &Path) -> PathBuf {
    folder.canonicalize().unwrap_or_else(|_| folder.to_owned())
}

fn home() -> Option<PathBuf> {
    env::home_dir().filter(|home| home.is_absolute())
}

#[cfg(target_os = "macos")]
fn data_dir(home: Option<&Path>) -> Option<PathBuf> {
    home.map(|home| home.join("Library/Application Support"))
}

#[cfg(windows)]
fn data_dir(_: Option<&Path>) -> Option<PathBuf> {
    absolute("APPDATA")
}

#[cfg(not(any(target_os = "macos", windows)))]
fn data_dir(home: Option<&Path>) -> Option<PathBuf> {
    absolute("XDG_DATA_HOME").or_else(|| home.map(|home| home.join(".local/share")))
}

#[cfg(target_os = "macos")]
fn download_dir(home: Option<&Path>) -> Option<PathBuf> {
    home.map(|home| home.join("Downloads"))
}

#[cfg(windows)]
fn download_dir(home: Option<&Path>) -> Option<PathBuf> {
    // People move this folder to another disk, and only the shell knows where to.
    windows::downloads().or_else(|| home.map(|home| home.join("Downloads")))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn download_dir(home: Option<&Path>) -> Option<PathBuf> {
    let home = home?;
    let config = config_dir()?;
    let named = std::fs::read_to_string(config.join("user-dirs.dirs")).ok();
    let named = named.and_then(|text| user_dir(&text, "XDG_DOWNLOAD_DIR", home));
    Some(named.unwrap_or_else(|| home.join("Downloads")))
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn config_dir() -> Option<PathBuf> {
    absolute("XDG_CONFIG_HOME").or_else(|| Some(env::home_dir()?.join(".config")))
}

fn absolute(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// One folder of `user-dirs.dirs`: `XDG_DOWNLOAD_DIR="$HOME/Downloads"`. The home folder itself
/// means that the folder is turned off.
#[cfg(not(any(target_os = "macos", windows)))]
fn user_dir(text: &str, name: &str, home: &Path) -> Option<PathBuf> {
    let value = text.lines().rev().find_map(|line| {
        line.trim()
            .strip_prefix(name)?
            .trim_start()
            .strip_prefix('=')?
            .trim()
            .strip_prefix('"')
    })?;
    let mut path = String::new();
    let mut chars = value.chars();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => path.push(chars.next()?),
            letter => path.push(letter),
        }
    }
    let path = match path.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(path),
    };
    let real = path.components().ne(home.components());
    (path.is_absolute() && real).then_some(path)
}

#[cfg(windows)]
pub(crate) use windows::wide_text;

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows tells known folders only through this function"
)]
mod windows {
    use std::path::PathBuf;
    use std::ptr;

    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath};

    /// The registry holds the same path, but Microsoft asks not to read it there.
    pub(super) fn downloads() -> Option<PathBuf> {
        let mut text: *mut u16 = ptr::null_mut();
        // SAFETY: both pointers are valid for the call, and a null token means this user.
        let result =
            unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, 0, ptr::null_mut(), &raw mut text) };
        // SAFETY: Windows gave null or a text that ends with a zero, and it is ours to free once.
        let path = unsafe {
            let path = wide_text(text);
            CoTaskMemFree(text.cast());
            PathBuf::from(path)
        };
        (result == 0 && path.is_absolute()).then_some(path)
    }

    /// The text that Windows wrote there, or an empty one for null.
    ///
    /// # Safety
    /// `text` is null, or points to a text that ends with a zero.
    pub(crate) unsafe fn wide_text(text: *const u16) -> String {
        if text.is_null() {
            return String::new();
        }
        // SAFETY: the caller promises that a zero comes, and nothing after it is read.
        let letters = unsafe {
            let mut length = 0;
            while *text.add(length) != 0 {
                length += 1;
            }
            std::slice::from_raw_parts(text, length)
        };
        String::from_utf16_lossy(letters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_computer_has_both() {
        let folders = Folders::find().unwrap();
        assert!(folders.data.is_absolute() && folders.downloads.is_absolute());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_download_folder_comes_from_the_desktop() {
        let home = Path::new("/home/a");
        let read = |text: &str| user_dir(text, "XDG_DOWNLOAD_DIR", home);
        let some = |path: &str| Some(PathBuf::from(path));
        let usual =
            "# comment\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOWNLOAD_DIR=\"$HOME/Hämtat\"\n";
        assert_eq!(read(usual), some("/home/a/Hämtat"));
        assert_eq!(
            read("XDG_DOWNLOAD_DIR=\"/first\"\nXDG_DOWNLOAD_DIR=\"/media/disk/a \\\"b\\\"\""),
            some("/media/disk/a \"b\"")
        );
        for odd in [
            "",
            "XDG_DOWNLOAD_DIR=\"$HOME\"",
            "XDG_DOWNLOAD_DIR=\"$HOME/\"",
            "XDG_DOWNLOAD_DIR=\"relative\"",
            "XDG_DOWNLOAD_DIR=\"/never closed",
            "XDG_DOWNLOAD_DIR=\"/ends in\\",
            "XDG_DOWNLOAD_DIRECTORY=\"/other\"",
            "#XDG_DOWNLOAD_DIR=\"/other\"",
        ] {
            assert_eq!(read(odd), None, "{odd}");
        }
    }
}
