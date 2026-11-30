//! Launchpad single-instance guard.
//!
//! Launchpad is a short-lived overlay, but the Dock can invoke it repeatedly
//! before the previous process has finished starting. A non-blocking `flock`
//! makes exactly one process the owner of the overlay. A second invocation
//! closes the owner, so clicking the Dock icon behaves as a toggle instead of
//! stacking multiple full-screen overlays.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;
use std::process;

/// Keep the returned file open for the lifetime of the Launchpad process; the
/// advisory lock is released automatically when the process exits.
pub fn claim() -> Result<Option<File>, String> {
    let path = lock_path();
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(&path)
        .map_err(|err| format!("无法创建启动台单实例锁 {}: {err}", path.display()))?;

    // SAFETY: `file` owns a valid file descriptor for the duration of the call.
    let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if locked != 0 {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::EWOULDBLOCK) {
            close_owner(&mut file);
            return Ok(None);
        }
        return Err(format!("无法锁定启动台单实例锁: {err}"));
    }

    file.set_len(0)
        .and_then(|_| file.seek(SeekFrom::Start(0)).map(|_| ()))
        .and_then(|_| write!(file, "{}", process::id()))
        .and_then(|_| file.flush())
        .map_err(|err| format!("无法写入启动台单实例锁: {err}"))?;

    Ok(Some(file))
}

fn close_owner(file: &mut File) {
    let mut pid = String::new();
    if file.read_to_string(&mut pid).is_err() {
        return;
    }
    let Ok(pid) = pid.trim().parse::<i32>() else {
        return;
    };
    if pid <= 1 {
        return;
    }

    // Avoid killing an unrelated process if the lock file was tampered with or
    // the owner was killed between the flock attempt and this read.
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    if comm.trim() != "yimi-launchpad" {
        return;
    }

    // SAFETY: sending SIGTERM to a PID we just checked by name is safe; the
    // owner is the only process allowed to hold this lock.
    unsafe {
        libc::kill(pid, libc::SIGTERM);
    }
}

fn lock_path() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    // SAFETY: getuid has no preconditions.
    let uid = unsafe { libc::getuid() };
    base.join(format!("yimi-launchpad-{uid}.lock"))
}
