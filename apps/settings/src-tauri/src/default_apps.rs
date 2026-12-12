//! XDG defaults through GIO. Each change affects one explicit MIME association.
use gio::prelude::*;
use serde::Serialize;

const TYPES: &[(&str, &str)] = &[
    ("x-scheme-handler/https", "浏览器 · HTTPS 网页"),
    ("x-scheme-handler/http", "浏览器 · HTTP 网页"),
    ("x-scheme-handler/mailto", "电子邮件"),
    ("inode/directory", "文件管理器"),
    ("application/pdf", "PDF 文档"),
    ("image/png", "PNG 图片"),
    ("image/jpeg", "JPEG 图片"),
    ("video/mp4", "MP4 视频"),
    ("audio/mpeg", "MP3 音频"),
    ("application/zip", "ZIP 压缩包"),
];

#[derive(Debug, Serialize)]
pub struct Application {
    id: String,
    name: String,
}
#[derive(Debug, Serialize)]
pub struct Association {
    mime: String,
    label: String,
    current: Option<Application>,
    applications: Vec<Application>,
}

fn choice(app: &gio::AppInfo) -> Option<Application> {
    let id = app.id()?.to_string();
    if id.is_empty() {
        return None;
    }
    Some(Application {
        id,
        name: app.display_name().to_string(),
    })
}

fn association(mime: &str, label: &str) -> Association {
    let current = gio::AppInfo::default_for_type(mime, false)
        .as_ref()
        .and_then(choice);
    let mut applications: Vec<_> = gio::AppInfo::all_for_type(mime)
        .iter()
        .filter(|app| app.should_show())
        .filter_map(choice)
        .collect();
    applications.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    let mut seen = std::collections::HashSet::new();
    applications.retain(|app| seen.insert(app.id.clone()));
    Association {
        mime: mime.into(),
        label: label.into(),
        current,
        applications,
    }
}

pub fn read() -> Vec<Association> {
    TYPES
        .iter()
        .map(|(mime, label)| association(mime, label))
        .collect()
}

pub fn change(mime: String, id: String) -> Result<Vec<Association>, String> {
    static UPDATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = UPDATE
        .try_lock()
        .map_err(|_| "默认应用操作正在进行，请稍后重试")?;
    let (_, label) = TYPES
        .iter()
        .find(|(kind, _)| *kind == mime)
        .ok_or("不支持的文件或链接类型")?;
    let snapshot = association(&mime, label);
    if !snapshot.applications.iter().any(|app| app.id == id) {
        return Err("应用已不可用或未注册此类型，请刷新后重试".into());
    }
    let app = gio::DesktopAppInfo::new(&id).ok_or("应用已卸载，请刷新后重试")?;
    if !app.should_show() {
        return Err("应用当前不可用".into());
    }
    app.set_as_default_for_type(&mime)
        .map_err(|e| format!("无法保存默认应用：{e}"))?;
    let actual = gio::AppInfo::default_for_type(&mime, false).and_then(|app| app.id());
    if actual.as_deref() != Some(id.as_str()) {
        return Err("已提交默认应用更改，但系统返回的默认程序不同，请刷新核对".into());
    }
    Ok(read())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unknown_types_and_unregistered_applications() {
        assert!(change("unsupported/type".into(), "anything.desktop".into()).is_err());
        assert!(change("application/pdf".into(), "../../../anything.desktop".into()).is_err());
    }

    #[test]
    fn isolated_xdg_defaults() {
        if std::env::var_os("YIMI_TEST_DEFAULT_APPS_CHILD").is_some() {
            let before = read();
            let pdf = before.iter().find(|a| a.mime == "application/pdf").unwrap();
            assert_eq!(pdf.applications.len(), 2);
            for id in ["yimi-test-one.desktop", "yimi-test-two.desktop"] {
                let after = change("application/pdf".into(), id.into()).unwrap();
                assert_eq!(
                    after
                        .iter()
                        .find(|a| a.mime == "application/pdf")
                        .unwrap()
                        .current
                        .as_ref()
                        .unwrap()
                        .id,
                    id
                );
            }
            assert!(change(
                "x-scheme-handler/https".into(),
                "yimi-test-one.desktop".into()
            )
            .is_err());
            let saved = std::fs::read_to_string(
                std::path::PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").unwrap())
                    .join("mimeapps.list"),
            )
            .unwrap();
            assert!(saved.contains("application/pdf=yimi-test-two.desktop"));
            assert!(saved.contains("text/plain=yimi-test-one.desktop"));
            return;
        }
        let root = std::env::temp_dir().join(format!("yimi-default-apps-{}", std::process::id()));
        std::fs::create_dir_all(root.join("data/applications")).unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::create_dir_all(root.join("empty")).unwrap();
        for suffix in ["one", "two"] {
            std::fs::write(root.join(format!("data/applications/yimi-test-{suffix}.desktop")), format!("[Desktop Entry]\nType=Application\nName=Yimi Test {suffix}\nExec=/bin/true %f\nMimeType=application/pdf;text/plain;\n")).unwrap();
        }
        std::fs::write(
            root.join("data/applications/mimeinfo.cache"),
            "[MIME Cache]\napplication/pdf=yimi-test-one.desktop;yimi-test-two.desktop;\n",
        )
        .unwrap();
        std::fs::write(
            root.join("config/mimeapps.list"),
            "[Default Applications]\ntext/plain=yimi-test-one.desktop;\n",
        )
        .unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "default_apps::tests::isolated_xdg_defaults",
                "--exact",
                "--nocapture",
            ])
            .env("YIMI_TEST_DEFAULT_APPS_CHILD", "1")
            .env("HOME", &root)
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_DIRS", root.join("empty"))
            .env("XDG_CONFIG_DIRS", root.join("empty"))
            .env("XDG_CURRENT_DESKTOP", "Yimi")
            .status()
            .unwrap();
        std::fs::remove_dir_all(root).unwrap();
        assert!(status.success());
    }

    #[test]
    #[ignore = "reads installed applications and current defaults; no writes"]
    fn live_default_apps() {
        println!("{}", serde_json::to_string(&read()).unwrap());
    }
}
