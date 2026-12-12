//! Read filesystem capacity without scanning directories or invoking a shell.
use serde::Serialize;
use std::{ffi::CString, mem::MaybeUninit, os::unix::ffi::OsStrExt, path::Path, time::SystemTime};

#[derive(Debug, Serialize)]
pub struct StorageVolume {
    pub name: String,
    pub path: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub reserved_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct StorageInfo {
    pub volumes: Vec<StorageVolume>,
    pub warnings: Vec<String>,
    pub updated_at: u64,
}

fn capacity(blocks: u64, free: u64, available: u64, block_size: u64) -> Result<[u64; 4], String> {
    if blocks == 0 || block_size == 0 {
        return Err("文件系统未返回有效容量".into());
    }
    let free = free.min(blocks);
    let available = available.min(free);
    let bytes = |value: u64| {
        value
            .checked_mul(block_size)
            .ok_or_else(|| "磁盘容量超出可表示范围".to_string())
    };
    Ok([
        bytes(blocks)?,
        bytes(blocks - free)?,
        bytes(available)?,
        bytes(free - available)?,
    ])
}

fn query(path: &Path, name: &str) -> Result<(u64, StorageVolume), String> {
    let c_path =
        CString::new(path.as_os_str().as_bytes()).map_err(|_| "磁盘路径无效".to_string())?;
    let mut stats = MaybeUninit::<libc::statvfs>::uninit();
    // statvfs initializes the entire output on success. The CString and output
    // allocation remain valid throughout this synchronous, read-only syscall.
    if unsafe { libc::statvfs(c_path.as_ptr(), stats.as_mut_ptr()) } != 0 {
        return Err(format!(
            "无法读取 {} 的存储空间：{}",
            path.display(),
            std::io::Error::last_os_error()
        ));
    }
    let stats = unsafe { stats.assume_init() };
    let block_size = if stats.f_frsize == 0 {
        stats.f_bsize
    } else {
        stats.f_frsize
    };
    let [total_bytes, used_bytes, available_bytes, reserved_bytes] =
        capacity(stats.f_blocks, stats.f_bfree, stats.f_bavail, block_size)?;
    Ok((
        stats.f_fsid,
        StorageVolume {
            name: name.into(),
            path: path.to_string_lossy().into_owned(),
            total_bytes,
            used_bytes,
            available_bytes,
            reserved_bytes,
        },
    ))
}

pub fn read() -> Result<StorageInfo, String> {
    let (system_id, system) = query(Path::new("/"), "系统磁盘")?;
    let mut volumes = vec![system];
    let mut warnings = Vec::new();
    // Show separately mounted home storage, but never count the root filesystem
    // twice when home lives on the same volume (including subvolume layouts).
    if let Some(home) = std::env::var_os("HOME") {
        match query(Path::new(&home), "用户目录所在磁盘") {
            Ok((id, volume)) if id != system_id => volumes.push(volume),
            Ok(_) => {}
            Err(error) => warnings.push(error),
        }
    }
    Ok(StorageInfo {
        volumes,
        warnings,
        updated_at: SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_secs(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capacity_distinguishes_reserved_from_user_available_space() {
        let [total, used, available, reserved] = capacity(100, 40, 32, 4096).unwrap();
        assert_eq!(
            [total, used, available, reserved],
            [409600, 245760, 131072, 32768]
        );
        assert_eq!(total, used + available + reserved);
    }
    #[test]
    fn impossible_counters_are_bounded_and_invalid_capacity_is_rejected() {
        assert_eq!(capacity(100, 150, 200, 1).unwrap(), [100, 0, 100, 0]);
        assert!(capacity(100, 40, 40, 0).is_err());
        assert!(capacity(0, 0, 0, 4096).is_err());
        assert!(capacity(u64::MAX, 0, 0, 4096).is_err());
    }
    #[test]
    fn actual_root_statistics_are_consistent_and_missing_paths_fail() {
        let (_, root) = query(Path::new("/"), "系统磁盘").unwrap();
        assert!(root.total_bytes > 0);
        assert_eq!(
            root.total_bytes,
            root.used_bytes + root.available_bytes + root.reserved_bytes
        );
        assert!(query(Path::new("/proc/yimi-storage-nonexistent"), "missing").is_err());
        println!("{}", serde_json::to_string(&root).unwrap());
    }
}
