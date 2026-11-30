// Launchpad 的持久化布局。
//
// 只负责“页面顺序 + 文件夹引用”的数据，不负责应用发现/图标。
// 文件位置：$XDG_DATA_HOME/yimi/launchpad/layout.toml
//         或 ~/.local/share/yimi/launchpad/layout.toml
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

pub const PAGE_SIZE: usize = 28;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Layout {
    pub schema: u32,
    pub pages: Vec<Vec<String>>,
    #[serde(default)]
    pub folders: Vec<Folder>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Folder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub apps: Vec<String>,
}

impl Layout {
    fn default_with(pages: Vec<Vec<String>>) -> Self {
        Self {
            schema: 1,
            pages,
            folders: Vec::new(),
        }
    }
}

fn data_home() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".local/share")
}

pub fn layout_path() -> PathBuf {
    data_home().join("yimi/launchpad/layout.toml")
}

fn current_app_ids() -> Vec<String> {
    yimi_desktop_index::list_apps()
        .into_iter()
        .map(|app| app.id)
        .filter(|id| id != "mapp:org.yimi.Launchpad")
        .collect()
}

fn pages_from(ids: Vec<String>) -> Vec<Vec<String>> {
    let mut pages: Vec<Vec<String>> = ids.chunks(PAGE_SIZE).map(|chunk| chunk.to_vec()).collect();
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    pages
}

fn normalize(mut layout: Layout, current_ids: &[String]) -> (Layout, bool) {
    let mut changed = false;
    if layout.schema == 0 {
        layout.schema = 1;
        changed = true;
    }
    if layout.pages.is_empty() {
        layout.pages.push(Vec::new());
        changed = true;
    }

    // 清理已经卸载/消失的条目。只在目录非空时清理，避免应用目录暂时
    // 不可读（例如 /Applications 挂载失败）时把整份布局清空。
    if !current_ids.is_empty() {
        let available: HashSet<&str> = current_ids.iter().map(String::as_str).collect();

        for folder in &mut layout.folders {
            let before = folder.apps.len();
            folder.apps.retain(|id| available.contains(id.as_str()));
            if folder.apps.len() != before {
                changed = true;
            }
        }
        let folder_count = layout.folders.len();
        layout.folders.retain(|folder| !folder.apps.is_empty());
        if layout.folders.len() != folder_count {
            changed = true;
        }

        let folder_ids: HashSet<&str> = layout
            .folders
            .iter()
            .map(|folder| folder.id.as_str())
            .collect();
        let page_count = layout.pages.len();
        let mut pages = Vec::with_capacity(page_count);
        for page in layout.pages.drain(..) {
            let before = page.len();
            let kept: Vec<String> = page
                .into_iter()
                .filter(|id| match id.strip_prefix("folder:") {
                    Some(folder_id) => folder_ids.contains(folder_id),
                    None => available.contains(id.as_str()),
                })
                .collect();
            if kept.len() != before {
                changed = true;
            }
            if !kept.is_empty() {
                pages.push(kept);
            }
        }
        if pages.is_empty() {
            pages.push(Vec::new());
        }
        if pages.len() != page_count {
            changed = true;
        }
        layout.pages = pages;
    }

    let mut seen = HashSet::new();
    for page in &layout.pages {
        for id in page {
            seen.insert(id.clone());
        }
    }
    for folder in &layout.folders {
        for id in &folder.apps {
            seen.insert(id.clone());
        }
    }

    for id in current_ids {
        if seen.contains(id) {
            continue;
        }
        let last = layout.pages.last_mut().expect("pages is not empty");
        if last.len() >= PAGE_SIZE {
            layout.pages.push(vec![id.clone()]);
        } else {
            last.push(id.clone());
        }
        seen.insert(id.clone());
        changed = true;
    }

    (layout, changed)
}

pub fn save(layout: &Layout) -> Result<(), String> {
    let path = layout_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("无法创建布局目录: {err}"))?;
    }
    let text = toml::to_string_pretty(layout).map_err(|err| format!("无法序列化布局: {err}"))?;
    fs::write(&path, text).map_err(|err| format!("无法写入 {}: {err}", path.display()))
}

pub fn load() -> Result<Layout, String> {
    let path = layout_path();
    let existed = path.is_file();
    let current = current_app_ids();

    let layout = if existed {
        let text = fs::read_to_string(&path)
            .map_err(|err| format!("无法读取 {}: {err}", path.display()))?;
        toml::from_str(&text).map_err(|err| format!("布局格式错误 {}: {err}", path.display()))?
    } else {
        Layout::default_with(pages_from(current.clone()))
    };

    let (layout, changed) = normalize(layout, &current);
    if !existed || changed {
        save(&layout)?;
    }
    Ok(layout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(count: usize) -> Vec<String> {
        (0..count)
            .map(|index| format!("desktop:app-{index}.desktop"))
            .collect()
    }

    #[test]
    fn builds_pages_of_28() {
        let pages = pages_from(ids(57));
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0].len(), 28);
        assert_eq!(pages[1].len(), 28);
        assert_eq!(pages[2].len(), 1);
    }

    #[test]
    fn drops_stale_apps_and_empty_folders() {
        let mut layout = Layout::default_with(vec![
            vec![
                "desktop:stale.desktop".to_string(),
                "folder:old-folder".to_string(),
            ],
            vec!["desktop:stale-2.desktop".to_string()],
        ]);
        layout.folders.push(Folder {
            id: "old-folder".to_string(),
            name: "旧文件夹".to_string(),
            icon: None,
            apps: vec!["desktop:stale.desktop".to_string()],
        });
        let (next, changed) = normalize(layout, &ids(2));
        assert!(changed);
        assert!(next.folders.is_empty());
        assert_eq!(
            next.pages[0],
            vec![
                "desktop:app-0.desktop".to_string(),
                "desktop:app-1.desktop".to_string()
            ]
        );
    }

    #[test]
    fn keeps_folders_with_available_apps() {
        let mut layout = Layout::default_with(vec![vec!["folder:dev".to_string()]]);
        layout.folders.push(Folder {
            id: "dev".to_string(),
            name: "开发".to_string(),
            icon: None,
            apps: vec!["desktop:app-0.desktop".to_string()],
        });
        let (next, changed) = normalize(layout, &ids(1));
        assert!(!changed);
        assert_eq!(next.folders.len(), 1);
        assert_eq!(
            next.folders[0].apps,
            vec!["desktop:app-0.desktop".to_string()]
        );
        assert_eq!(next.pages[0], vec!["folder:dev".to_string()]);
    }

    #[test]
    fn appends_missing_apps_to_last_page() {
        let layout = Layout::default_with(vec![vec!["desktop:old.desktop".to_string()]]);
        let (next, changed) = normalize(layout, &ids(2));
        assert!(changed);
        assert_eq!(next.pages[0].len(), 2);
        assert_eq!(next.pages[0][0], "desktop:app-0.desktop");
        assert_eq!(next.pages[0][1], "desktop:app-1.desktop");
    }

    #[test]
    fn pages_round_trip_through_toml() {
        let layout = Layout::default_with(vec![vec!["desktop:firefox-esr.desktop".to_string()]]);
        let text = toml::to_string_pretty(&layout).unwrap();
        let parsed: Layout = toml::from_str(&text).unwrap();
        assert_eq!(parsed.pages, layout.pages);
    }
}
