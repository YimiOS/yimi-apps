//! `.mapp` / `.iapp` 应用包识别。
//!
//! 文件管理器把应用包当作**单个可执行应用**显示；这里只解析 `Info.toml`
//! 的 id/显示名/图标，不复制 `desktop-index` 的启动逻辑。启动仍调用
//! `yimi-desktop-index::launch`，保证 `.iapp` 继续走沙箱。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleKind {
    Mapp,
    Iapp,
}

impl BundleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mapp => "mapp",
            Self::Iapp => "iapp",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub kind: BundleKind,
    /// `None` 表示 Info.toml 无效或 exec 缺失；UI 显示“损坏的应用”。
    pub id: Option<String>,
    pub name: String,
    pub icon: Option<PathBuf>,
}

impl Bundle {
    pub fn canonical_id(&self) -> Option<String> {
        self.id
            .as_ref()
            .map(|id| format!("{}:{id}", self.kind.as_str()))
    }
}

#[derive(Deserialize)]
struct Info {
    #[serde(default)]
    id: String,
    #[serde(default)]
    bundle_name: String,
    #[serde(default)]
    exec: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    names: HashMap<String, String>,
}

/// 目录名以 `.mapp` / `.iapp` 结尾时返回应用包信息；普通目录返回 `None`。
pub fn detect(path: &Path) -> Option<Bundle> {
    if !path.is_dir() {
        return None;
    }
    let extension = path.extension()?.to_str()?;
    let kind = match extension {
        "mapp" => BundleKind::Mapp,
        "iapp" => BundleKind::Iapp,
        _ => return None,
    };
    let fallback_name = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "应用".to_string());

    let Ok(text) = fs::read_to_string(path.join("Info.toml")) else {
        return Some(Bundle {
            kind,
            id: None,
            name: fallback_name,
            icon: None,
        });
    };
    let Ok(info) = toml::from_str::<Info>(&text) else {
        return Some(Bundle {
            kind,
            id: None,
            name: fallback_name,
            icon: None,
        });
    };

    let exec = if info.exec.is_empty() {
        "AppRun"
    } else {
        info.exec.as_str()
    };
    let valid = !info.id.is_empty()
        && !exec.starts_with('/')
        && !exec.split('/').any(|part| part == "..")
        && path.join(exec).is_file();
    let name = localized_name(&info, &fallback_name);
    let icon = bundle_icon(path, &info.icon);

    Some(Bundle {
        kind,
        id: valid.then(|| info.id.clone()),
        name,
        icon,
    })
}

fn localized_name(info: &Info, fallback: &str) -> String {
    for key in ["zh_CN", "default"] {
        if let Some(name) = info.names.get(key) {
            if !name.is_empty() {
                return name.clone();
            }
        }
    }
    if !info.bundle_name.is_empty() {
        return info.bundle_name.clone();
    }
    fallback.to_string()
}

fn bundle_icon(dir: &Path, icon: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if !icon.is_empty() {
        let path = Path::new(icon);
        if !path.is_absolute() && !icon.split('/').any(|part| part == "..") {
            candidates.push(dir.join(path));
            if path.extension().is_none() {
                candidates.push(dir.join(format!("{icon}.png")));
                candidates.push(dir.join(format!("{icon}.svg")));
            }
        }
    }
    for fallback in ["Resources/icon.png", ".DirIcon", "icon.png"] {
        candidates.push(dir.join(fallback));
    }
    candidates.into_iter().find(|path| path.is_file())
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
            "yimi-files-bundle-{tag}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detects_a_valid_mapp() {
        let root = temp_dir("valid");
        let app = root.join("Demo.mapp");
        fs::create_dir_all(app.join("bin")).unwrap();
        fs::create_dir_all(app.join("Resources")).unwrap();
        fs::write(app.join("bin/demo"), b"#!/bin/sh\n").unwrap();
        fs::write(app.join("Resources/icon.png"), b"png").unwrap();
        fs::write(
            app.join("Info.toml"),
            r#"
id = "org.yimi.Demo"
bundle_name = "Demo"
exec = "bin/demo"
icon = "Resources/icon.png"
[names]
default = "演示"
zh_CN = "演示"
"#,
        )
        .unwrap();

        let bundle = detect(&app).expect("bundle");
        assert_eq!(bundle.kind, BundleKind::Mapp);
        assert_eq!(bundle.canonical_id().as_deref(), Some("mapp:org.yimi.Demo"));
        assert_eq!(bundle.name, "演示");
        assert!(bundle.icon.is_some());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn marks_missing_or_broken_bundles_invalid() {
        let root = temp_dir("broken");
        let app = root.join("Broken.iapp");
        fs::create_dir_all(&app).unwrap();
        let bundle = detect(&app).expect("extension should still be a bundle");
        assert_eq!(bundle.kind, BundleKind::Iapp);
        assert!(bundle.canonical_id().is_none());
        assert_eq!(bundle.name, "Broken");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_parent_path_in_exec() {
        let root = temp_dir("escape");
        let app = root.join("Escape.mapp");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("Info.toml"), "id = \"a\"\nexec = \"../evil\"\n").unwrap();
        assert!(detect(&app).unwrap().canonical_id().is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
