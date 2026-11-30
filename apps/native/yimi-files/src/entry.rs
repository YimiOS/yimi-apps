//! 目录项模型与真实文件系统枚举。
//!
//! M0 只做浏览器需要的只读信息；复制/移动/回收站等操作在后续里程碑
//! 走 GIO（见 `docs/apps/files.md`），不要在这里堆文件操作。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::bundle::{self, Bundle};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub modified: Option<i64>,
    pub kind_label: String,
    pub icon: String,
    /// `.mapp` / `.iapp` 应用包；普通目录/文件为 None。
    pub bundle: Option<Bundle>,
}

pub fn read_directory(path: &Path, show_hidden: bool) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(path)? {
        let Ok(item) = item else {
            continue;
        };
        let name = item.file_name().to_string_lossy().into_owned();
        if name == "." || name == ".." {
            continue;
        }
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let item_path = item.path();
        let link_meta = fs::symlink_metadata(&item_path).ok();
        let is_symlink = link_meta
            .as_ref()
            .map(|meta| meta.file_type().is_symlink())
            .unwrap_or(false);
        // 符号链接按目标展示；目标不可读时退回链接本身的信息。
        let meta = fs::metadata(&item_path).ok().or(link_meta);
        let is_dir = meta.as_ref().map(|meta| meta.is_dir()).unwrap_or(false);
        let size = meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
        let modified = meta
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs() as i64);
        let bundle = if is_dir {
            bundle::detect(&item_path)
        } else {
            None
        };
        let (kind_label, icon) = if let Some(bundle) = &bundle {
            let label = if bundle.id.is_some() {
                "应用"
            } else {
                "损坏的应用"
            };
            (
                label.to_string(),
                "application-x-executable-symbolic".to_string(),
            )
        } else {
            describe(&item_path, is_dir)
        };
        let name = bundle
            .as_ref()
            .map(|bundle| bundle.name.clone())
            .unwrap_or(name);
        entries.push(Entry {
            path: item_path,
            name,
            is_dir,
            is_symlink,
            size,
            modified,
            kind_label,
            icon,
            bundle,
        });
    }
    entries.sort_by(|a, b| {
        category(a)
            .cmp(&category(b))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

/// 文件夹 → 应用包 → 普通文件；应用包不按文件夹排序。
fn category(entry: &Entry) -> u8 {
    if entry.bundle.is_some() {
        1
    } else if entry.is_dir {
        0
    } else {
        2
    }
}

fn describe(path: &Path, is_dir: bool) -> (String, String) {
    if is_dir {
        return ("文件夹".to_string(), "folder-symbolic".to_string());
    }
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "bmp" | "svg" | "heic" => {
            ("图片".to_string(), "image-x-generic-symbolic".to_string())
        }
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => {
            ("视频".to_string(), "video-x-generic-symbolic".to_string())
        }
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" => {
            ("音频".to_string(), "audio-x-generic-symbolic".to_string())
        }
        "pdf" => ("PDF".to_string(), "x-office-document-symbolic".to_string()),
        "zip" | "tar" | "gz" | "xz" | "7z" | "rar" | "zst" | "bz2" => (
            "压缩包".to_string(),
            "package-x-generic-symbolic".to_string(),
        ),
        "txt" | "md" | "toml" | "json" | "yaml" | "yml" | "rs" | "ts" | "tsx" | "js" | "css"
        | "html" | "xml" | "sh" | "py" | "c" | "h" | "cpp" | "log" => {
            ("文本".to_string(), "text-x-generic-symbolic".to_string())
        }
        "desktop" => (
            "桌面入口".to_string(),
            "application-x-executable-symbolic".to_string(),
        ),
        "mapp" | "iapp" => (
            "应用包".to_string(),
            "package-x-generic-symbolic".to_string(),
        ),
        _ => ("文件".to_string(), "text-x-generic-symbolic".to_string()),
    }
}

pub fn format_size(size: u64, is_dir: bool) -> String {
    if is_dir {
        return "—".to_string();
    }
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = size as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{size} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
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
        let dir =
            std::env::temp_dir().join(format!("yimi-files-{tag}-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lists_directories_first_and_filters_hidden() {
        let dir = temp_dir("list");
        fs::create_dir(dir.join("zeta")).unwrap();
        fs::write(dir.join("alpha.txt"), b"hello").unwrap();
        fs::write(dir.join(".hidden"), b"secret").unwrap();

        let entries = read_directory(&dir, false).unwrap();
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["zeta", "alpha.txt"]);
        assert!(entries[0].is_dir);
        assert_eq!(entries[1].size, 5);
        assert_eq!(entries[1].kind_label, "文本");

        let entries = read_directory(&dir, true).unwrap();
        assert!(entries.iter().any(|entry| entry.name == ".hidden"));

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size(0, false), "0 B");
        assert_eq!(format_size(1023, false), "1023 B");
        assert_eq!(format_size(1024, false), "1.0 KiB");
        assert_eq!(format_size(1536, false), "1.5 KiB");
        assert_eq!(format_size(4096, true), "—");
    }
}
