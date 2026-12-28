//! Files while they are downloaded. Everything here may wait for the disk, so it runs on threads
//! that may wait.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use bloodlust_link::protocol::Allocate;

/// Opens the file or makes it, with the folders above it, and gives it its size where that is
/// wanted. What it has is kept. Also says how long it was.
pub(crate) fn open(path: &Path, size: Option<u64>, allocate: Allocate) -> io::Result<(File, u64)> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    let length = file.metadata()?.len();
    if allocate != Allocate::Full {
        system::may_have_holes(&file);
    }
    if let Some(size) = size.filter(|size| *size > length && allocate != Allocate::None) {
        if allocate == Allocate::Full {
            system::reserve(&file, size)?;
        }
        file.set_len(size)?;
    }
    Ok((file, length))
}

/// Brings everything to the disk and closes the file, cut to `length` where one is given.
pub(crate) fn close(file: &File, length: Option<u64>) -> io::Result<()> {
    if let Some(length) = length {
        file.set_len(length)?;
    }
    file.sync_all()
}

/// Several lanes write to one file at once, each at its own place.
pub(crate) fn write_at(file: &File, bytes: &[u8], at: u64) -> io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::FileExt::write_all_at(file, bytes, at);
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileExt;
        let (mut left, mut at) = (bytes, at);
        while !left.is_empty() {
            match file.seek_write(left, at) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(count) => {
                    left = left.get(count..).unwrap_or_default();
                    at += count as u64;
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
#[expect(unsafe_code, reason = "the standard library cannot reserve space")]
mod system {
    use std::fs::File;
    use std::io;
    use std::os::fd::AsRawFd;

    /// Files have holes here without a word.
    pub(super) fn may_have_holes(_: &File) {}

    /// Takes the space now, where the file system can do that. Where it cannot, the file has its
    /// size all the same.
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    pub(super) fn reserve(file: &File, size: u64) -> io::Result<()> {
        let size = libc::off_t::try_from(size).map_err(io::Error::other)?;
        loop {
            // SAFETY: the file is open for as long as the call runs.
            #[cfg(target_os = "linux")]
            let done = unsafe { libc::fallocate(file.as_raw_fd(), 0, 0, size) } == 0;
            // SAFETY: the same.
            #[cfg(target_os = "freebsd")]
            let done = unsafe { libc::posix_fallocate(file.as_raw_fd(), 0, size) } == 0;
            if done {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            match error.raw_os_error() {
                Some(libc::EINTR) => {}
                Some(libc::EOPNOTSUPP | libc::ENOSYS | libc::EINVAL) => return Ok(()),
                _ => return Err(error),
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn reserve(file: &File, size: u64) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        let taken = file.metadata()?.blocks() * 512;
        let Ok(missing @ 1..) = libc::off_t::try_from(size.saturating_sub(taken)) else {
            return Ok(());
        };
        let mut wish = libc::fstore_t {
            fst_flags: libc::F_ALLOCATEALL,
            fst_posmode: libc::F_PEOFPOSMODE,
            fst_offset: 0,
            fst_length: missing,
            fst_bytesalloc: 0,
        };
        // SAFETY: the file is open and the struct is ours for as long as the call runs.
        let done = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_PREALLOCATE, &raw mut wish) };
        if done != -1 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        // Only this one matters: other file systems have no such call.
        if error.raw_os_error() == Some(libc::ENOSPC) {
            Err(error)
        } else {
            Ok(())
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "freebsd", target_os = "macos")))]
    pub(super) fn reserve(_: &File, _: u64) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(windows)]
#[expect(unsafe_code, reason = "the standard library cannot reserve space")]
mod system {
    use std::fs::File;
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::ptr;

    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ALLOCATION_INFO, FileAllocationInfo, SetFileInformationByHandle,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_SPARSE;

    /// Without this, a byte in the middle of a new file makes Windows write zeros up to there.
    /// Not every file system can do it, and all goes well without.
    pub(super) fn may_have_holes(file: &File) {
        let mut unused = 0;
        // SAFETY: the file is open, and no buffer goes in or out.
        unsafe {
            DeviceIoControl(
                file.as_raw_handle(),
                FSCTL_SET_SPARSE,
                ptr::null(),
                0,
                ptr::null_mut(),
                0,
                &raw mut unused,
                ptr::null_mut(),
            );
        }
    }

    pub(super) fn reserve(file: &File, size: u64) -> io::Result<()> {
        let wish = FILE_ALLOCATION_INFO {
            AllocationSize: i64::try_from(size).map_err(io::Error::other)?,
        };
        // SAFETY: the file is open and the struct is ours, with the size that is said.
        let done = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileAllocationInfo,
                (&raw const wish).cast(),
                u32::try_from(size_of_val(&wish)).unwrap_or_default(),
            )
        };
        if done == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}
