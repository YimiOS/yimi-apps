// Yimi Search：居中 overlay，搜索应用、窗口，执行命令、计算和网页搜索。
//
// Tauri 在 Linux 上使用 GTK3，所以和顶栏/Dock 一样：
// 新建一个未 realize 的 GtkApplicationWindow，把 Tauri 的 WebView 搬进去，
// 再初始化 layer-shell，Overlay 层、键盘独占。
use gtk::prelude::*;
use gtk_layer_shell::{Edge, Layer, LayerShell};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use tauri::Manager;
use yimi_desktop_index::{
    launch as desktop_launch, list_app_usage as desktop_list_app_usage,
    list_apps as desktop_list_apps, resolve_icon, AppUsage,
};

const LAUNCHER_WIDTH: i32 = 680;
const LAUNCHER_HEIGHT: i32 = 480;

fn niri_bin() -> String {
    std::env::var("YIMI_NIRI_BIN").unwrap_or_else(|_| "niri".to_string())
}

const FILE_SEARCH_MAX_RESULTS: usize = 20;
const FILE_SEARCH_MAX_VISITED: usize = 4000;
const FILE_SEARCH_MAX_DEPTH: usize = 4;
const FILE_SEARCH_BUDGET: Duration = Duration::from_millis(700);
const FILE_SEARCH_SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    ".cache",
    "target",
    "dist",
    "build",
    "vendor",
    "__pycache__",
    ".local",
    ".config",
    ".ssh",
    ".gnupg",
    "snap",
    "Trash",
];

#[derive(serde::Serialize, Clone, Debug)]
struct LauncherApp {
    id: String,
    kind: String,
    name: String,
    comment: String,
    icon_data: Option<String>,
    terminal: bool,
    enhanced: bool,
}

#[derive(serde::Serialize, Clone, Debug)]
struct FileEntry {
    path: String,
    name: String,
    is_dir: bool,
    parent: String,
}

fn file_search_root() -> Option<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
}

fn skip_search_dir(name: &str) -> bool {
    name.starts_with('.')
        || name.ends_with(".iapp")
        || name.ends_with(".mapp")
        || FILE_SEARCH_SKIP_DIRS.contains(&name)
}

fn search_files_in(root: &Path, query: &str) -> Vec<FileEntry> {
    let needle = query.trim().to_lowercase();
    if needle.chars().count() < 2 {
        return Vec::new();
    }

    let started = Instant::now();
    let mut visited = 0usize;
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut results = Vec::new();

    'walk: while let Some((dir, depth)) = stack.pop() {
        if visited >= FILE_SEARCH_MAX_VISITED || started.elapsed() > FILE_SEARCH_BUDGET {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if visited >= FILE_SEARCH_MAX_VISITED || started.elapsed() > FILE_SEARCH_BUDGET {
                break 'walk;
            }
            visited += 1;
            let path = entry.path();
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            if metadata.file_type().is_symlink() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let is_dir = metadata.is_dir();
            if is_dir && skip_search_dir(name) {
                continue;
            }
            let lowered = name.to_lowercase();
            if lowered.contains(&needle) {
                let parent = path
                    .parent()
                    .map(|parent| parent.to_string_lossy().into_owned())
                    .unwrap_or_default();
                results.push(FileEntry {
                    path: path.to_string_lossy().into_owned(),
                    name: name.to_string(),
                    is_dir,
                    parent,
                });
            }
            if is_dir && depth < FILE_SEARCH_MAX_DEPTH {
                stack.push((path, depth + 1));
            }
        }
    }

    let score = |name: &str| {
        let lowered = name.to_lowercase();
        if lowered == needle {
            0
        } else if lowered.starts_with(&needle) {
            1
        } else {
            2
        }
    };
    results.sort_by(|left, right| {
        score(&left.name)
            .cmp(&score(&right.name))
            .then_with(|| left.name.len().cmp(&right.name.len()))
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    results.truncate(FILE_SEARCH_MAX_RESULTS);
    results
}

#[tauri::command]
async fn search_files(query: String) -> Vec<FileEntry> {
    let Some(root) = file_search_root() else {
        return Vec::new();
    };
    tauri::async_runtime::spawn_blocking(move || search_files_in(&root, &query))
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    let candidate = PathBuf::from(&path);
    if !candidate.is_absolute() {
        return Err("只能打开绝对路径".to_string());
    }
    let canonical = fs::canonicalize(&candidate).map_err(|err| format!("无法访问路径: {err}"))?;
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "无法确定主目录".to_string())?;
    let home = fs::canonicalize(home).map_err(|err| format!("无法访问主目录: {err}"))?;
    if !canonical.starts_with(&home) {
        return Err("只能打开主目录内的文件".to_string());
    }
    Command::new("xdg-open")
        .arg(&canonical)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("无法打开文件: {err}"))
}

#[tauri::command]
fn list_apps() -> Vec<LauncherApp> {
    desktop_list_apps()
        .into_iter()
        .map(|app| LauncherApp {
            id: app.id,
            kind: app.kind,
            name: app.name,
            comment: app.comment,
            icon_data: resolve_icon(&app.icon, 32),
            terminal: app.terminal,
            enhanced: app.enhanced,
        })
        .collect()
}

#[tauri::command]
fn app_usage() -> Vec<AppUsage> {
    desktop_list_app_usage()
}

#[tauri::command]
fn launch_app(app: tauri::AppHandle, id: String) -> Result<(), String> {
    desktop_launch(&id)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn niri_ipc(args: Vec<String>) -> Result<String, String> {
    let bin = niri_bin();
    let output = Command::new(&bin)
        .arg("msg")
        .arg("--json")
        .args(&args)
        .output()
        .map_err(|err| format!("无法执行 {bin}: {err}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    String::from_utf8(output.stdout).map_err(|err| err.to_string())
}

#[tauri::command]
fn focus_window(id: u64) -> Result<(), String> {
    let output = Command::new(niri_bin())
        .args(["msg", "action", "focus-window", "--id", &id.to_string()])
        .output()
        .map_err(|err| format!("无法聚焦窗口: {err}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(())
}

#[tauri::command]
fn run_command(id: String) -> Result<(), String> {
    let niri = niri_bin();
    let result = match id.as_str() {
        "logout" => Command::new(&niri)
            .args(["msg", "action", "quit", "--skip-confirmation"])
            .spawn(),
        "reboot" => Command::new("systemctl").arg("reboot").spawn(),
        "poweroff" => Command::new("systemctl").arg("poweroff").spawn(),
        "settings" => Command::new("yimi-settings").spawn(),
        "launchpad" => Command::new("yimi-launchpad").spawn(),
        "terminal" => Command::new("/Applications/Terminal.mapp/bin/terminal").spawn(),
        "files" => Command::new("nautilus").spawn(),
        "browser" => Command::new("firefox-esr").spawn(),
        other => return Err(format!("未知命令: {other}")),
    };
    result
        .map(|_| ())
        .map_err(|err| format!("命令执行失败: {err}"))
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("只能打开 http(s) URL".to_string());
    }
    Command::new("firefox-esr")
        .arg(&url)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("无法打开浏览器: {err}"))
}

#[tauri::command]
fn copy_text(text: String) -> Result<(), String> {
    let status = Command::new("wl-copy")
        .arg(&text)
        .status()
        .map_err(|err| format!("无法写入剪贴板: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("wl-copy 写入剪贴板失败".to_string())
    }
}

#[tauri::command]
fn calculate(expression: String) -> Result<String, String> {
    let value = eval_expression(&expression)?;
    Ok(format_number(value))
}

fn eval_expression(input: &str) -> Result<f64, String> {
    let mut parser = Parser {
        input: input.as_bytes(),
        pos: 0,
    };
    let value = parser.expr()?;
    parser.skip_ws();
    if parser.pos != parser.input.len() {
        return Err(format!("无法解析: {}", &input[parser.pos..]));
    }
    if !value.is_finite() {
        return Err("结果不是有限数".to_string());
    }
    Ok(value)
}

fn format_number(value: f64) -> String {
    if (value.fract()).abs() < 1e-9 {
        return format!("{value:.0}");
    }
    let mut text = format!("{value:.10}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.input.len() && self.input[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.input.get(self.pos).copied()
    }

    fn expr(&mut self) -> Result<f64, String> {
        let mut value = self.term()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    value += self.term()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    value -= self.term()?;
                }
                _ => return Ok(value),
            }
        }
    }

    fn term(&mut self) -> Result<f64, String> {
        let mut value = self.factor()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.pos += 1;
                    value *= self.factor()?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let divisor = self.factor()?;
                    if divisor == 0.0 {
                        return Err("不能除以零".to_string());
                    }
                    value /= divisor;
                }
                Some(b'%') => {
                    self.pos += 1;
                    let divisor = self.factor()?;
                    if divisor == 0.0 {
                        return Err("不能对零取余".to_string());
                    }
                    value %= divisor;
                }
                _ => return Ok(value),
            }
        }
    }

    fn factor(&mut self) -> Result<f64, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'+') => {
                self.pos += 1;
                self.factor()
            }
            Some(b'-') => {
                self.pos += 1;
                Ok(-self.factor()?)
            }
            Some(b'(') => {
                self.pos += 1;
                let value = self.expr()?;
                self.skip_ws();
                if self.peek() != Some(b')') {
                    return Err("缺少右括号".to_string());
                }
                self.pos += 1;
                Ok(value)
            }
            Some(byte) if byte.is_ascii_digit() || byte == b'.' => {
                let start = self.pos;
                while let Some(byte) = self.input.get(self.pos) {
                    if !(byte.is_ascii_digit() || *byte == b'.') {
                        break;
                    }
                    self.pos += 1;
                }
                let text = std::str::from_utf8(&self.input[start..self.pos]).unwrap_or("");
                text.parse::<f64>().map_err(|_| format!("无效数字: {text}"))
            }
            Some(byte) => Err(format!("无法解析字符: {}", byte as char)),
            None => Err("表达式为空".to_string()),
        }
    }
}

/// 读取 niri 当前 output 的逻辑尺寸。GTK 在嵌套 niri 里可能报告宿主机的
/// monitor 尺寸，直接用 GDK 会把 launcher 放到屏幕外，所以优先问 niri。
fn niri_output_size() -> Option<(i32, i32)> {
    let output = Command::new(niri_bin())
        .args(["msg", "--json", "outputs"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let first = value.as_object()?.values().next()?;
    let logical = first.get("logical")?;
    Some((
        logical.get("width")?.as_i64()? as i32,
        logical.get("height")?.as_i64()? as i32,
    ))
}

#[tauri::command]
fn close_launcher(app: tauri::AppHandle) {
    app.exit(0);
}

#[allow(deprecated)]
fn setup_launcher(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "main window missing"))?;

    main.hide()?;

    let original = main.gtk_window()?;
    let gtk_app = original.application().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "gtk application missing")
    })?;

    let window = gtk::ApplicationWindow::new(&gtk_app);
    window.set_app_paintable(true);
    window.set_title("Yimi Search");
    window.set_decorated(false);
    window.set_resizable(false);
    window.set_skip_taskbar_hint(true);
    if let Some(screen) = gtk::gdk::Screen::default() {
        if let Some(visual) = screen.rgba_visual() {
            window.set_visual(Some(&visual));
        }
    }
    let css = gtk::CssProvider::new();
    let _ = css.load_from_data(b"window { background-color: transparent; }");
    window
        .style_context()
        .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let vbox = main.default_vbox()?;
    original.remove(&vbox);
    window.add(&vbox);
    vbox.set_hexpand(true);
    vbox.set_vexpand(true);

    // 优先使用 niri 的逻辑 output 尺寸；GTK 在嵌套会话里可能拿到宿主 monitor。
    let (logical_width, logical_height) = niri_output_size().unwrap_or_else(|| {
        gtk::gdk::Display::default()
            .and_then(|display| display.primary_monitor())
            .map(|monitor| {
                let geometry = monitor.geometry();
                let scale = monitor.scale_factor().max(1);
                (geometry.width() / scale, geometry.height() / scale)
            })
            .unwrap_or((1920, 1080))
    });
    let width = (logical_width - 80).clamp(360, LAUNCHER_WIDTH);
    let height = (logical_height - 80).clamp(240, LAUNCHER_HEIGHT);
    let left = ((logical_width - width) / 2).max(0);
    let top = ((logical_height - height) / 2).max(0);
    window.set_default_size(width, height);
    window.set_size_request(width, height);
    window.set_height_request(height);
    eprintln!(
        "[yimi-search] output={logical_width}x{logical_height} window={width}x{height} at {left},{top}"
    );

    window.init_layer_shell();
    window.set_namespace("yimi-launcher");
    window.set_layer(Layer::Overlay);
    window.set_anchor(Edge::Top, true);
    window.set_anchor(Edge::Left, true);
    window.set_layer_shell_margin(Edge::Top, top);
    window.set_layer_shell_margin(Edge::Left, left);
    window.set_exclusive_zone(0);
    window.set_keyboard_interactivity(true);

    window.show_all();
    window.present();
    vbox.grab_focus();

    std::mem::forget(window);
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            niri_ipc,
            list_apps,
            app_usage,
            launch_app,
            focus_window,
            run_command,
            open_url,
            copy_text,
            calculate,
            search_files,
            open_path,
            close_launcher
        ])
        .setup(|app| {
            setup_launcher(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("运行 Yimi Search 时出错");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_arithmetic() {
        assert_eq!(eval_expression("1 + 2 * 3").unwrap(), 7.0);
        assert_eq!(eval_expression("(1 + 2) * 3").unwrap(), 9.0);
        assert_eq!(eval_expression("-4 + 10 / 2").unwrap(), 1.0);
        assert_eq!(eval_expression("10 % 4").unwrap(), 2.0);
    }

    #[test]
    fn rejects_invalid_expressions() {
        assert!(eval_expression("1 / 0").is_err());
        assert!(eval_expression("(1 + 2").is_err());
        assert!(eval_expression("hello").is_err());
        assert!(eval_expression("1 +").is_err());
    }

    #[test]
    fn formats_numbers() {
        assert_eq!(format_number(3.0), "3");
        assert_eq!(format_number(1.5), "1.5");
        assert_eq!(format_number(1.0 / 3.0), "0.3333333333");
    }

    #[test]
    fn searches_files_and_skips_ignored_directories() {
        let root = std::env::temp_dir().join(format!(
            "yimi-search-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("Documents")).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::create_dir_all(root.join("node_modules")).unwrap();
        fs::write(root.join("Documents/Report.txt"), "ok").unwrap();
        fs::write(root.join(".hidden/Report.txt"), "hidden").unwrap();
        fs::write(root.join("node_modules/Report.txt"), "ignored").unwrap();

        let results = search_files_in(&root, "report");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Report.txt");
        assert!(!results[0].is_dir);
        assert!(results[0].path.ends_with("Documents/Report.txt"));
        assert!(search_files_in(&root, "r").is_empty());

        let _ = fs::remove_dir_all(root);
    }
}
