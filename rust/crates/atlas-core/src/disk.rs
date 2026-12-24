//! Making a rename last through a power cut.
//!
//! A file is replaced safely by writing a temporary one, forcing it to the disk and renaming it into place. The rename
//! itself is a change to the *folder*, and on Unix it is only certain to be on the disk once the folder is synced too.
//! Not every file system allows that (some refuse to open a folder, some refuse to sync one), and a device that has such
//! a disk must still work: that isn't a failure, only an answer the caller has to know about.

use std::io;
use std::path::Path;

/// Forces the renames done in `dir` to the disk. `Ok(true)`: they are there. `Ok(false)`: this file system (or
/// Windows) doesn't let a folder be synced, so an older file could come back after a power cut. `Err`: the disk itself
/// failed or is full, so nothing can be assumed.
pub fn sync_folder(dir: &Path) -> io::Result<bool> {
    if cfg!(unix) { answer(std::fs::File::open(dir).and_then(|d| d.sync_all())) } else { Ok(false) }
}

/// Tells "the disk failed" (EIO, ENOSPC, EDQUOT) from "folders can't be synced here" (everything else: EINVAL, EACCES,
/// ENOTSUP, …; which one it is differs per file system).
fn answer(r: io::Result<()>) -> io::Result<bool> {
    const EIO: i32 = 5;
    const ENOSPC: i32 = 28;
    const EDQUOT: i32 = 122;
    match r {
        Ok(()) => Ok(true),
        Err(e) if matches!(e.raw_os_error(), Some(EIO | ENOSPC | EDQUOT)) => Err(e),
        Err(_) => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_file_system_that_refuses_is_not_a_failure_and_a_broken_disk_is() {
        assert!(answer(Ok(())).unwrap());
        for refused in [1, 9, 13, 21, 22, 38, 95] {
            assert!(!answer(Err(io::Error::from_raw_os_error(refused))).unwrap(), "errno {refused}");
        }
        for broken in [5, 28, 122] {
            assert!(answer(Err(io::Error::from_raw_os_error(broken))).is_err(), "errno {broken}");
        }
    }
}
