//! How much more fits on a disk.

use std::io;
use std::path::Path;

/// Free bytes for this person on the disk of the folder, which may not be there yet.
pub(super) fn free(folder: &Path) -> io::Result<u64> {
    let there = folder.ancestors().find(|folder| folder.is_dir());
    ask(there.unwrap_or(folder))
}

#[cfg(unix)]
#[expect(unsafe_code, reason = "the standard library does not know free space")]
fn ask(folder: &Path) -> io::Result<u64> {
    use std::ffi::CString;
    use std::mem::MaybeUninit;
    use std::os::unix::ffi::OsStrExt;

    let folder = CString::new(folder.as_os_str().as_bytes())?;
    let mut found = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the text ends with a zero, and the struct is ours for as long as the call runs.
    if unsafe { libc::statvfs(folder.as_ptr(), found.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call has filled it.
    let found = unsafe { found.assume_init() };
    #[expect(
        clippy::allow_attributes,
        reason = "the widths of these fields differ between systems"
    )]
    #[allow(
        clippy::useless_conversion,
        clippy::unnecessary_cast,
        reason = "the same"
    )]
    let free = u64::from(found.f_bavail).saturating_mul(found.f_frsize as u64);
    Ok(free)
}

#[cfg(windows)]
#[expect(unsafe_code, reason = "the standard library does not know free space")]
fn ask(folder: &Path) -> io::Result<u64> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let folder: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: the text ends with a zero, the number is ours, and the others may be null.
    let done = unsafe {
        GetDiskFreeSpaceExW(
            folder.as_ptr(),
            &raw mut free,
            ptr::null_mut(),
            ptr::null_mut(),
        )
    };
    if done == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(free)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_not_there_yet_has_the_space_of_its_disk() {
        let here = std::env::temp_dir();
        let some = free(&here).unwrap();
        assert!(some > 0);
        let later = free(&here.join("not/yet/there")).unwrap();
        assert!(some.abs_diff(later) < 1 << 30);
    }
}
