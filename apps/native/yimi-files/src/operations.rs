//! 基础文件操作：校验、唯一目标名、递归复制/移动、删除。
//!
//! 这些函数不碰 GTK；浏览器在后台线程里调用它们，完成后回主线程刷新。

use std::fs;
use std::path::{Path, PathBuf};

use yimi_appkit::adw::gio::prelude::*;

pub fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." {
        return Err("名称不能为空，也不能是 . 或 ..".to_string());
    }
    if name.contains('/') || name.contains('\0') {
        return Err("名称不能包含 /".to_string());
    }
    Ok(())
}

pub fn unique_destination(destination: &Path) -> PathBuf {
    if !destination.exists() {
        return destination.to_path_buf();
    }
    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    let stem = destination
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "文件".to_string());
    let extension = destination
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy()))
        .unwrap_or_default();
    for index in 1.. {
        let suffix = if index == 1 {
            " (副本)".to_string()
        } else {
            format!(" (副本 {index})")
        };
        let candidate = parent.join(format!("{stem}{suffix}{extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!()
}

pub fn copy_path(source: &Path, destination: &Path) -> Result<(), String> {
    if source.is_dir() && destination.starts_with(source) {
        return Err("不能把文件夹复制到自身内部".to_string());
    }
    let metadata =
        fs::symlink_metadata(source).map_err(|err| format!("{}: {err}", source.display()))?;
    if metadata.file_type().is_symlink() {
        let target = fs::read_link(source).map_err(|err| format!("{}: {err}", source.display()))?;
        std::os::unix::fs::symlink(&target, destination)
            .map_err(|err| format!("{}: {err}", destination.display()))?;
        return Ok(());
    }
    if metadata.is_dir() {
        fs::create_dir_all(destination)
            .map_err(|err| format!("{}: {err}", destination.display()))?;
        let entries = fs::read_dir(source).map_err(|err| format!("{}: {err}", source.display()))?;
        for entry in entries {
            let entry = entry.map_err(|err| format!("{}: {err}", source.display()))?;
            copy_path(&entry.path(), &destination.join(entry.file_name()))?;
        }
        return Ok(());
    }
    fs::copy(source, destination)
        .map(|_| ())
        .map_err(|err| format!("{}: {err}", destination.display()))
}

pub fn move_path(source: &Path, destination: &Path) -> Result<(), String> {
    if source.is_dir() && destination.starts_with(source) {
        return Err("不能把文件夹移动到自身内部".to_string());
    }
    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(rename_error) => {
            // 跨文件系统时 rename 会失败；退回 copy + delete。
            copy_path(source, destination)?;
            remove_path(source).map_err(|err| format!("{err}（rename: {rename_error}）"))
        }
    }
}

pub fn remove_path(path: &Path) -> Result<(), String> {
    let metadata =
        fs::symlink_metadata(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let result = if metadata.is_dir() && !metadata.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    result.map_err(|err| format!("{}: {err}", path.display()))
}

pub fn trash_path(path: &Path) -> Result<(), String> {
    let file = yimi_appkit::adw::gio::File::for_path(path);
    file.trash(None::<&yimi_appkit::adw::gio::Cancellable>)
        .map_err(|err| format!("{}: {err}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "yimi-files-ops-{tag}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn validates_names() {
        assert!(validate_name("report.txt").is_ok());
        assert!(validate_name("").is_err());
        assert!(validate_name(".").is_err());
        assert!(validate_name("..").is_err());
        assert!(validate_name("a/b").is_err());
    }

    #[test]
    fn copies_directories_and_files() {
        let root = temp_dir("copy");
        fs::create_dir_all(root.join("src/sub")).unwrap();
        fs::write(root.join("src/sub/a.txt"), b"a").unwrap();
        copy_path(&root.join("src"), &root.join("dst")).unwrap();
        assert_eq!(fs::read(root.join("dst/sub/a.txt")).unwrap(), b"a");

        move_path(&root.join("dst"), &root.join("moved")).unwrap();
        assert!(root.join("moved/sub/a.txt").exists());
        assert!(!root.join("dst").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn finds_a_copy_name() {
        let root = temp_dir("unique");
        let file = root.join("a.txt");
        fs::write(&file, b"a").unwrap();
        let next = unique_destination(&file);
        assert_eq!(next.file_name().unwrap(), "a (副本).txt");
        fs::write(&next, b"b").unwrap();
        let third = unique_destination(&file);
        assert_eq!(third.file_name().unwrap(), "a (副本 2).txt");
        fs::remove_dir_all(root).unwrap();
    }
}
