// Yimi Dock：底部 layer-shell 应用栏。
//
// 和面板一样，Tauri 在 Linux 上是 GTK3，所以必须新建一个未 realize 的
// GtkApplicationWindow，把 Tauri 的 WebView vbox 搬进去，再初始化 layer shell。
use gtk::prelude::*;
use gtk_layer_shell::{Edge, Layer, LayerShell};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{Emitter, Manager};
use yimi_desktop_index::{
    launch as desktop_launch, list_apps as desktop_list_apps, resolve_icon, AppEntry,
};

const DOCK_DEFAULT_WIDTH: i32 = 340;
const DOCK_HEIGHT: i32 = 56;
const DOCK_MARGIN: i32 = 12;
const DOCK_EXCLUSIVE: i32 = DOCK_HEIGHT + DOCK_MARGIN;
const DOCK_MAX_WIDTH: i32 = 900;

static DOCK_WIDTH_REQUEST: AtomicI32 = AtomicI32::new(DOCK_DEFAULT_WIDTH);
static DOCK_MENU_STATE: Mutex<Option<DockMenuPayload>> = Mutex::new(None);

thread_local! {
    /// 右键菜单是独立的全屏 overlay，避免被 56px 的 Dock surface 裁切。
    static DOCK_MENU_WINDOW: RefCell<Option<gtk::ApplicationWindow>> = const { RefCell::new(None) };
}

fn niri_bin() -> String {
    std::env::var("YIMI_NIRI_BIN").unwrap_or_else(|_| "niri".to_string())
}

fn spawn_detached(program: &str, args: &[&str]) -> Result<(), String> {
    let mut child = std::process::Command::new(program)
        .args(args)
        .spawn()
        .map_err(|err| format!("无法执行 {program}: {err}"))?;
    // The Shell process is long-lived; reap the child so repeated Dock/Launcher
    // launches don't accumulate zombies.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// 执行 `niri msg --json <args>`，供 Dock 查询窗口列表。
#[tauri::command]
fn niri_ipc(args: Vec<String>) -> Result<String, String> {
    let bin = niri_bin();
    let output = std::process::Command::new(&bin)
        .arg("msg")
        .arg("--json")
        .args(&args)
        .output()
        .map_err(|err| format!("无法执行 {bin}: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("niri msg 失败: {}", stderr.trim()));
    }

    String::from_utf8(output.stdout).map_err(|err| format!("niri 输出不是 UTF-8: {err}"))
}

#[tauri::command]
fn focus_window(id: u64) -> Result<(), String> {
    let bin = niri_bin();
    let output = std::process::Command::new(&bin)
        .arg("msg")
        .arg("action")
        .arg("focus-window")
        .arg("--id")
        .arg(id.to_string())
        .output()
        .map_err(|err| format!("无法执行 {bin}: {err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[tauri::command]
fn resize_dock(width: u32) -> Result<(), String> {
    let width = (width as i32).clamp(DOCK_DEFAULT_WIDTH, DOCK_MAX_WIDTH);
    DOCK_WIDTH_REQUEST.store(width, Ordering::Relaxed);
    Ok(())
}

fn app_matches(app: &AppEntry, target: &str) -> bool {
    let canonical = app
        .id
        .split_once(':')
        .map(|(_, id)| id)
        .unwrap_or(&app.id)
        .to_lowercase();
    canonical == target
        || canonical.replace(' ', "-") == target
        || app.icon.to_lowercase() == target
}

/// Resolve app icons for the Dock. Search and Launchpad use the same
/// desktop-index icon resolver, so all three surfaces show the same assets.
#[tauri::command]
fn app_icons(app_ids: Vec<String>) -> HashMap<String, Option<String>> {
    let apps = desktop_list_apps();
    let mut icons = HashMap::new();
    for requested in app_ids {
        let target = requested.to_lowercase();
        let found = apps.iter().find(|app| app_matches(app, &target));
        icons.insert(requested, found.and_then(|app| resolve_icon(&app.icon, 32)));
    }
    icons
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct DockLayout {
    #[serde(default)]
    pinned: Vec<String>,
}

const DOCK_MAX_PINNED: usize = 32;
const DOCK_MAX_APP_ID_LEN: usize = 128;

fn dock_config_path() -> Result<PathBuf, String> {
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .ok_or_else(|| "HOME 或 XDG_CONFIG_HOME 未设置".to_string())?;
    Ok(config_home.join("yimi").join("dock.json"))
}

fn sanitize_pinned(app_ids: Vec<String>) -> Vec<String> {
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for app_id in app_ids {
        let app_id = app_id.trim().to_string();
        if app_id.is_empty()
            || app_id.len() > DOCK_MAX_APP_ID_LEN
            || app_id.chars().any(char::is_control)
        {
            continue;
        }
        let normalized = app_id.to_lowercase();
        if seen.insert(normalized) {
            result.push(app_id);
            if result.len() == DOCK_MAX_PINNED {
                break;
            }
        }
    }
    result
}

fn load_dock_layout() -> Result<DockLayout, String> {
    let path = dock_config_path()?;
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<DockLayout>(&text)
            .map_err(|err| format!("Dock 布局解析失败: {err}")),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(DockLayout::default()),
        Err(err) => Err(format!("Dock 布局读取失败: {err}")),
    }
}

#[tauri::command]
fn dock_pinned() -> Result<Vec<String>, String> {
    Ok(sanitize_pinned(load_dock_layout()?.pinned))
}

#[tauri::command]
fn set_dock_pinned(app_ids: Vec<String>) -> Result<(), String> {
    let path = dock_config_path()?;
    let layout = DockLayout {
        pinned: sanitize_pinned(app_ids),
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("Dock 配置目录创建失败: {err}"))?;
    }
    let json = serde_json::to_string_pretty(&layout)
        .map_err(|err| format!("Dock 布局序列化失败: {err}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|err| format!("Dock 布局写入失败: {err}"))?;
    std::fs::rename(&tmp, &path).map_err(|err| format!("Dock 布局替换失败: {err}"))
}

#[tauri::command]
fn launch_pinned_app(app_id: String) -> Result<(), String> {
    let target = app_id.trim().to_lowercase();
    if target.is_empty() {
        return Err("应用 ID 为空".to_string());
    }
    let apps = desktop_list_apps();
    let app = apps
        .iter()
        .find(|app| app_matches(app, &target))
        .ok_or_else(|| format!("找不到应用: {app_id}"))?;
    desktop_launch(&app.id)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DockMenuRequest {
    app_id: String,
    label: String,
    key: String,
    #[serde(default)]
    custom: bool,
    #[serde(default)]
    can_pin: bool,
    #[serde(default)]
    running: bool,
    #[serde(default)]
    window_id: Option<u64>,
    /// WebView 的屏幕坐标；优先于 GDK 指针位置，避免 layer-shell 下取到 (0, 0)。
    #[serde(default)]
    x: Option<i32>,
    #[serde(default)]
    y: Option<i32>,
    /// WebView 内的点击坐标；用于在 layer-shell 下可靠地换算 Dock 屏幕位置。
    #[serde(default)]
    client_x: Option<i32>,
    #[serde(default)]
    client_y: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DockMenuPayload {
    app_id: String,
    label: String,
    key: String,
    custom: bool,
    can_pin: bool,
    running: bool,
    window_id: Option<u64>,
    left: i32,
    top: i32,
    bottom: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DockMenuAction {
    action: String,
    app_id: String,
    key: String,
    #[serde(default)]
    custom: bool,
    #[serde(default)]
    window_id: Option<u64>,
}

fn dock_screen_size() -> (i32, i32) {
    gtk::gdk::Display::default()
        .and_then(|display| display.primary_monitor())
        .map(|monitor| {
            let geometry = monitor.geometry();
            (geometry.width(), geometry.height())
        })
        .unwrap_or((1920, 1080))
}

fn dock_pointer_position() -> Option<(i32, i32)> {
    let display = gtk::gdk::Display::default()?;
    let seat = display.default_seat()?;
    let pointer = seat.pointer()?;
    let (_, x, y) = pointer.position();
    Some((x, y))
}

fn hide_dock_menu_window() {
    DOCK_MENU_WINDOW.with(|cell| {
        if let Some(window) = cell.borrow().as_ref() {
            window.set_keyboard_interactivity(false);
            window.hide();
        }
    });
}

/// 在鼠标位置弹出 Semi 右键菜单。菜单是独立的 layer-shell overlay，
/// 避免被 Dock 的 56px surface 裁切。
#[tauri::command]
fn show_dock_menu(app: tauri::AppHandle, menu: DockMenuRequest) -> Result<(), String> {
    let app_id = menu.app_id.trim().to_string();
    if app_id.is_empty() {
        return Err("应用 ID 为空".to_string());
    }
    let label = if menu.label.trim().is_empty() {
        app_id.clone()
    } else {
        menu.label.trim().to_string()
    };

    let emitter = app.clone();
    app.run_on_main_thread(move || {
        const MENU_WIDTH: i32 = 220;
        let item_count = 1
            + i32::from(menu.can_pin)
            + i32::from(menu.custom)
            + i32::from(menu.running && menu.window_id.is_some());
        // 标题 26px + 每项 32px + 上下内边距 12px，留出与鼠标的间距。
        let menu_height = 12 + 26 + 32 * item_count;
        let (screen_width, screen_height) = dock_screen_size();
        let dock_width = DOCK_WIDTH_REQUEST
            .load(Ordering::Relaxed)
            .max(DOCK_DEFAULT_WIDTH);
        let dock_left = ((screen_width - dock_width) / 2).max(0);
        let dock_top = (screen_height - DOCK_HEIGHT - DOCK_MARGIN).max(0);
        let (cursor_x, cursor_y, from_dock) = match (menu.client_x, menu.client_y) {
            // client 坐标始终相对 Dock WebView，换算成屏幕坐标最可靠。
            (Some(client_x), Some(client_y)) if client_x >= 0 && client_y >= 0 => {
                (dock_left + client_x, dock_top + client_y, true)
            }
            // WebKit 在 layer-shell 上可能给出 (0, 0)；这种坐标不可信，回退到 GDK 指针。
            _ => match (menu.x, menu.y) {
                (Some(x), Some(y)) if x > 0 || y > 0 => (x, y, false),
                _ => {
                    let (x, y) =
                        dock_pointer_position().unwrap_or((screen_width / 2, screen_height - 80));
                    (x, y, false)
                }
            },
        };
        let left = (cursor_x - MENU_WIDTH / 2).clamp(8, (screen_width - MENU_WIDTH - 8).max(8));
        // Dock 弹窗始终贴在 Dock 上沿，不能压住 Dock 的 56px surface。
        let anchor_y = if from_dock { dock_top } else { cursor_y };
        let mut top = anchor_y - menu_height - 12;
        if top < 8 {
            top = anchor_y + 12;
        }
        let top = top.clamp(8, (screen_height - menu_height - 8).max(8));
        // Dock 菜单用 bottom 锚定，避免菜单实际高度变化时压住 Dock。
        let bottom = if from_dock {
            Some(DOCK_HEIGHT + DOCK_MARGIN + 12)
        } else {
            None
        };

        let payload = DockMenuPayload {
            app_id,
            label,
            key: menu.key,
            custom: menu.custom,
            can_pin: menu.can_pin,
            running: menu.running,
            window_id: menu.window_id,
            left,
            top,
            bottom,
        };
        if let Ok(mut state) = DOCK_MENU_STATE.lock() {
            *state = Some(payload.clone());
        }
        let _ = emitter.emit("dock-menu-open", &payload);
        DOCK_MENU_WINDOW.with(|cell| {
            if let Some(window) = cell.borrow().as_ref() {
                // 菜单是模态的：显示时接收 Esc/方向键，关闭后立即归还键盘焦点。
                window.show_all();
                // 先 map 再切换键盘交互，避免在 layer surface 尚未创建时触发 GTK popup 路径。
                window.set_keyboard_interactivity(true);
                window.queue_draw();
            }
        });
    })
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn close_dock_menu(app: tauri::AppHandle) -> Result<(), String> {
    app.run_on_main_thread(|| {
        if let Ok(mut state) = DOCK_MENU_STATE.lock() {
            *state = None;
        }
        hide_dock_menu_window();
    })
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn dock_menu_payload() -> Option<DockMenuPayload> {
    DOCK_MENU_STATE.lock().ok().and_then(|state| state.clone())
}

#[tauri::command]
fn close_window(id: u64) -> Result<(), String> {
    let bin = niri_bin();
    let output = std::process::Command::new(&bin)
        .arg("msg")
        .arg("action")
        .arg("close-window")
        .arg("--id")
        .arg(id.to_string())
        .output()
        .map_err(|err| format!("无法执行 {bin}: {err}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[tauri::command]
fn dock_menu_action(app: tauri::AppHandle, action: DockMenuAction) -> Result<(), String> {
    match action.action.as_str() {
        "open" => {
            let focused = action
                .window_id
                .map(|id| focus_window(id).is_ok())
                .unwrap_or(false);
            if !focused {
                if action.custom {
                    launch_pinned_app(action.app_id.clone())?;
                } else if launch_pinned_app(action.app_id.clone()).is_err() {
                    // 启动台/搜索等基础固定项没有对应的应用目录条目，
                    // 继续走 launch_app 的内置白名单。
                    launch_app(action.key.clone())?;
                }
            }
        }
        "pin" => {
            let mut ids = dock_pinned()?;
            if !ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(action.app_id.trim()))
            {
                ids.push(action.app_id.trim().to_string());
            }
            set_dock_pinned(ids)?;
            app.emit("dock-pinned-changed", ())
                .map_err(|err| err.to_string())?;
        }
        "unpin" => {
            let ids = dock_pinned()?
                .into_iter()
                .filter(|id| !id.eq_ignore_ascii_case(action.app_id.trim()))
                .collect();
            set_dock_pinned(ids)?;
            app.emit("dock-pinned-changed", ())
                .map_err(|err| err.to_string())?;
        }
        "close" => {
            let id = action.window_id.ok_or_else(|| "窗口已关闭".to_string())?;
            close_window(id)?;
        }
        other => return Err(format!("未知的 Dock 菜单动作: {other}")),
    }

    close_dock_menu(app)
}

#[tauri::command]
fn open_trash() -> Result<(), String> {
    spawn_detached("nautilus", &["trash://"])
}

#[tauri::command]
fn launch_app(app: String) -> Result<(), String> {
    let (program, args): (&str, &[&str]) = match app.as_str() {
        "launchpad" => {
            let bundled = "/Applications/Launchpad.mapp/bin/yimi-launchpad";
            if Path::new(bundled).is_file() {
                (bundled, &[])
            } else {
                ("yimi-launchpad", &[])
            }
        }
        "launcher" => ("yimi-launcher", &[]),
        "terminal" => ("alacritty", &[]),
        "browser" => ("firefox", &[]),
        "files" => ("nautilus", &[]),
        "settings" => ("yimi-settings", &[]),
        other => return Err(format!("未知应用: {other}")),
    };
    spawn_detached(program, args)
}

#[allow(deprecated)]
fn setup_dock(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "main window missing"))?;

    main.hide()?;

    let original = main.gtk_window()?;
    let gtk_app = original.application().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "gtk application missing")
    })?;

    let dock = gtk::ApplicationWindow::new(&gtk_app);
    dock.set_app_paintable(true);
    dock.set_title("Yimi Dock");
    dock.set_decorated(false);
    dock.set_resizable(false);
    dock.set_skip_taskbar_hint(true);
    dock.set_default_size(DOCK_DEFAULT_WIDTH, DOCK_HEIGHT);
    dock.set_size_request(DOCK_DEFAULT_WIDTH, DOCK_HEIGHT);
    dock.set_height_request(DOCK_HEIGHT);

    // 让 GTK 窗口本身透明，圆角/阴影交给 WebView 里的 .dock 绘制。
    if let Some(screen) = gtk::gdk::Screen::default() {
        if let Some(visual) = screen.rgba_visual() {
            dock.set_visual(Some(&visual));
        }
    }
    let css = gtk::CssProvider::new();
    let _ = css.load_from_data(b"window { background-color: transparent; }");
    dock.style_context()
        .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let vbox = main.default_vbox()?;
    original.remove(&vbox);
    dock.add(&vbox);
    vbox.set_hexpand(true);
    vbox.set_vexpand(true);

    dock.init_layer_shell();
    dock.set_namespace("yimi-dock");
    dock.set_layer(Layer::Top);
    dock.set_anchor(Edge::Bottom, true);
    dock.set_layer_shell_margin(Edge::Bottom, DOCK_MARGIN);
    dock.set_exclusive_zone(DOCK_EXCLUSIVE);
    dock.set_keyboard_interactivity(false);

    let resize_target = dock.clone();
    let mut last_width = DOCK_DEFAULT_WIDTH;
    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        let width = DOCK_WIDTH_REQUEST.load(Ordering::Relaxed);
        if width != last_width {
            last_width = width;
            resize_target.set_size_request(width, DOCK_HEIGHT);
            resize_target.set_default_size(width, DOCK_HEIGHT);
            resize_target.resize(width, DOCK_HEIGHT);
            resize_target.queue_resize();
        }
        gtk::glib::ControlFlow::Continue
    });

    dock.show_all();
    std::mem::forget(dock);
    Ok(())
}

#[allow(deprecated)]
fn setup_dock_menu(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let source = app
        .get_webview_window("menu")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "menu window missing"))?;
    source.hide()?;

    let original = source.gtk_window()?;
    let gtk_app = original.application().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "gtk application missing")
    })?;

    let (screen_width, screen_height) = dock_screen_size();
    let menu = gtk::ApplicationWindow::new(&gtk_app);
    menu.set_app_paintable(true);
    menu.set_title("Yimi Dock Menu");
    menu.set_decorated(false);
    menu.set_resizable(false);
    menu.set_skip_taskbar_hint(true);
    menu.set_default_size(screen_width, screen_height);
    menu.set_size_request(screen_width, screen_height);

    if let Some(screen) = gtk::gdk::Screen::default() {
        if let Some(visual) = screen.rgba_visual() {
            menu.set_visual(Some(&visual));
        }
    }
    let css = gtk::CssProvider::new();
    let _ = css.load_from_data(b"window { background-color: transparent; }");
    menu.style_context()
        .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let vbox = source.default_vbox()?;
    original.remove(&vbox);
    menu.add(&vbox);
    vbox.set_hexpand(true);
    vbox.set_vexpand(true);

    menu.init_layer_shell();
    menu.set_namespace("yimi-dock-menu");
    menu.set_layer(Layer::Overlay);
    menu.set_anchor(Edge::Top, true);
    menu.set_anchor(Edge::Left, true);
    menu.set_anchor(Edge::Right, true);
    menu.set_anchor(Edge::Bottom, true);
    menu.set_exclusive_zone(0);
    menu.set_keyboard_interactivity(false);
    menu.hide();

    DOCK_MENU_WINDOW.with(|cell| {
        *cell.borrow_mut() = Some(menu.clone());
    });
    std::mem::forget(menu);

    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            niri_ipc,
            focus_window,
            resize_dock,
            app_icons,
            dock_pinned,
            set_dock_pinned,
            launch_pinned_app,
            show_dock_menu,
            close_dock_menu,
            dock_menu_payload,
            dock_menu_action,
            close_window,
            open_trash,
            launch_app
        ])
        .setup(|app| {
            setup_dock(app)?;
            setup_dock_menu(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("运行 Yimi Dock 时出错");
}

#[cfg(test)]
mod tests {
    use super::{dock_pinned, sanitize_pinned, set_dock_pinned};

    #[test]
    fn pinned_ids_are_trimmed_deduplicated_and_bounded() {
        let ids = vec![
            " clash-verge ".to_string(),
            "Clash-Verge".to_string(),
            "".to_string(),
            "bad\nid".to_string(),
            "cc-switch".to_string(),
        ];
        assert_eq!(sanitize_pinned(ids), vec!["clash-verge", "cc-switch"]);
    }

    #[test]
    fn pinned_ids_are_limited_to_32() {
        let ids = (0..40).map(|index| format!("app-{index}")).collect();
        assert_eq!(sanitize_pinned(ids).len(), 32);
    }

    #[test]
    fn pinned_layout_roundtrips_through_config_file() {
        let dir =
            std::env::temp_dir().join(format!("yimi-dock-layout-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let previous = std::env::var_os("XDG_CONFIG_HOME");
        std::env::set_var("XDG_CONFIG_HOME", &dir);

        set_dock_pinned(vec![
            " Clash-Verge ".to_string(),
            "clash-verge".to_string(),
            "bad\nid".to_string(),
        ])
        .unwrap();
        assert_eq!(dock_pinned().unwrap(), vec!["Clash-Verge"]);

        match previous {
            Some(value) => std::env::set_var("XDG_CONFIG_HOME", value),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
