// Linux 上 Tauri 使用 GTK3；顶栏与控制中心需要变成 layer-shell 表面。
// 这里沿用社区验证过的做法：新建一个未 realize 的 GtkApplicationWindow，
// 把 Tauri 默认 vbox（里面是 WebView）搬过去，再对**新窗口**初始化 layer shell。
use gtk::prelude::*;
use gtk_layer_shell::{Edge, Layer, LayerShell};
use std::cell::RefCell;
use tauri::Manager;

mod indicators;
mod tray;

thread_local! {
    /// 控制中心是一个单独的 layer-shell overlay，需要单独持有窗口引用。
    static CONTROL_WINDOW: RefCell<Option<gtk::ApplicationWindow>> = const { RefCell::new(None) };
    /// 左侧系统菜单也是独立 overlay，避免被 36px 顶栏 surface 裁切。
    static MENU_WINDOW: RefCell<Option<gtk::ApplicationWindow>> = const { RefCell::new(None) };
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

/// 执行 `niri msg --json <args>`，供顶栏查询工作区/窗口。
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

/// 显示/隐藏右上角的 Semi 控制中心。
#[tauri::command]
fn toggle_control_center(app: tauri::AppHandle) -> Result<(), String> {
    app.run_on_main_thread(|| {
        CONTROL_WINDOW.with(|cell| {
            let window = cell.borrow();
            let Some(window) = window.as_ref() else {
                eprintln!("[yimi-panel] 控制中心窗口尚未创建");
                return;
            };
            if window.is_visible() {
                window.hide();
            } else {
                // 两个 overlay 不同时悬浮。
                MENU_WINDOW.with(|menu| {
                    if let Some(menu) = menu.borrow().as_ref() {
                        menu.hide();
                    }
                });
                window.show_all();
            }
        });
    })
    .map_err(|err| err.to_string())
}

/// 显示/隐藏左上角的 Yimi 系统菜单。
#[tauri::command]
fn toggle_system_menu(app: tauri::AppHandle) -> Result<(), String> {
    app.run_on_main_thread(|| {
        MENU_WINDOW.with(|cell| {
            let window = cell.borrow();
            let Some(window) = window.as_ref() else {
                eprintln!("[yimi-panel] 系统菜单窗口尚未创建");
                return;
            };
            if window.is_visible() {
                window.hide();
            } else {
                CONTROL_WINDOW.with(|control| {
                    if let Some(control) = control.borrow().as_ref() {
                        control.hide();
                    }
                });
                window.show_all();
            }
        });
    })
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn system_indicators() -> indicators::SystemIndicators {
    indicators::snapshot()
}

#[tauri::command]
fn toggle_mute() -> Result<(), String> {
    indicators::toggle_mute()
}

#[tauri::command]
fn toggle_input_method() -> Result<(), String> {
    indicators::toggle_input_method()
}

#[tauri::command]
fn tray_items() -> Result<Vec<tray::TrayItem>, String> {
    tray::items()
}

#[tauri::command]
fn activate_tray_item(name: String, x: i32, y: i32) -> Result<(), String> {
    tray::activate(name, x, y)
}

#[tauri::command]
fn tray_context_menu(name: String, x: i32, y: i32) -> Result<(), String> {
    tray::context_menu(name, x, y)
}

#[tauri::command]
fn open_settings() -> Result<(), String> {
    spawn_detached("yimi-settings", &[])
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
fn power_action(action: String) -> Result<(), String> {
    match action.as_str() {
        "logout" => {
            let niri = niri_bin();
            spawn_detached(&niri, &["msg", "action", "quit", "--skip-confirmation"])
        }
        "reboot" => spawn_detached("systemctl", &["reboot"]),
        "poweroff" => spawn_detached("systemctl", &["poweroff"]),
        other => Err(format!("未知电源操作: {other}")),
    }
}

/// 把 Tauri WebView 搬进一个新建的 GtkApplicationWindow。
#[allow(deprecated)]
fn make_layer_window(
    source: &tauri::WebviewWindow,
    title: &str,
    transparent: bool,
) -> Result<gtk::ApplicationWindow, Box<dyn std::error::Error>> {
    source.hide()?;

    let original = source.gtk_window()?;
    let gtk_app = original.application().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "gtk application missing")
    })?;

    let window = gtk::ApplicationWindow::new(&gtk_app);
    window.set_app_paintable(true);
    window.set_title(title);
    window.set_decorated(false);
    window.set_resizable(false);
    window.set_skip_taskbar_hint(true);

    if let Some(screen) = gtk::gdk::Screen::default() {
        if let Some(visual) = screen.rgba_visual() {
            window.set_visual(Some(&visual));
        }
    }

    let css = gtk::CssProvider::new();
    let css_data: &[u8] = if transparent {
        b"window { background-color: transparent; }"
    } else {
        b"window { background-color: #16161a; }"
    };
    let _ = css.load_from_data(css_data);
    window
        .style_context()
        .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let vbox = source.default_vbox()?;
    original.remove(&vbox);
    window.add(&vbox);
    vbox.set_hexpand(true);
    vbox.set_vexpand(true);

    Ok(window)
}

#[allow(deprecated)]
fn setup_panel(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "main window missing"))?;

    let panel = make_layer_window(&main, "Yimi Panel", false)?;
    let width = gtk::gdk::Display::default()
        .and_then(|display| display.primary_monitor())
        .map(|monitor| monitor.geometry().width())
        .unwrap_or(1280);
    panel.set_default_size(width, 36);
    panel.set_size_request(width, 36);
    panel.set_height_request(36);

    panel.init_layer_shell();
    panel.set_namespace("yimi-panel");
    panel.set_layer(Layer::Top);
    panel.set_anchor(Edge::Top, true);
    panel.set_anchor(Edge::Left, true);
    panel.set_anchor(Edge::Right, true);
    panel.set_exclusive_zone(36);
    panel.set_keyboard_interactivity(false);

    panel.show_all();
    std::mem::forget(panel);
    Ok(())
}

fn primary_screen_size() -> (i32, i32) {
    gtk::gdk::Display::default()
        .and_then(|display| display.primary_monitor())
        .map(|monitor| {
            let geometry = monitor.geometry();
            (geometry.width(), geometry.height())
        })
        .unwrap_or((1920, 1080))
}

#[allow(deprecated)]
fn setup_control_center(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let source = app.get_webview_window("control").ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "control window missing")
    })?;

    // 用一个全屏透明 overlay，卡片位置由 CSS 固定。这样不依赖 layer-shell
    // 的 Right/Bottom 锚点在部分合成器上的实现，也避免窗口尺寸被裁剪。
    let (screen_width, screen_height) = primary_screen_size();
    let control = make_layer_window(&source, "Yimi Control Center", true)?;
    control.set_default_size(screen_width, screen_height);
    control.set_size_request(screen_width, screen_height);
    control.set_height_request(screen_height);

    control.init_layer_shell();
    control.set_namespace("yimi-control");
    control.set_layer(Layer::Overlay);
    control.set_anchor(Edge::Top, true);
    control.set_anchor(Edge::Left, true);
    control.set_anchor(Edge::Right, true);
    control.set_anchor(Edge::Bottom, true);
    control.set_exclusive_zone(0);
    control.set_keyboard_interactivity(false);
    control.hide();

    CONTROL_WINDOW.with(|cell| {
        *cell.borrow_mut() = Some(control.clone());
    });
    std::mem::forget(control);
    Ok(())
}

#[allow(deprecated)]
fn setup_system_menu(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let source = app
        .get_webview_window("menu")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "menu window missing"))?;

    let (screen_width, screen_height) = primary_screen_size();
    let menu = make_layer_window(&source, "Yimi System Menu", true)?;
    menu.set_default_size(screen_width, screen_height);
    menu.set_size_request(screen_width, screen_height);
    menu.set_height_request(screen_height);

    menu.init_layer_shell();
    menu.set_namespace("yimi-menu");
    menu.set_layer(Layer::Overlay);
    menu.set_anchor(Edge::Top, true);
    menu.set_anchor(Edge::Left, true);
    menu.set_anchor(Edge::Right, true);
    menu.set_anchor(Edge::Bottom, true);
    menu.set_exclusive_zone(0);
    menu.set_keyboard_interactivity(false);
    menu.hide();

    MENU_WINDOW.with(|cell| {
        *cell.borrow_mut() = Some(menu.clone());
    });
    std::mem::forget(menu);
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            niri_ipc,
            toggle_control_center,
            toggle_system_menu,
            open_settings,
            focus_window,
            system_indicators,
            toggle_mute,
            toggle_input_method,
            tray_items,
            activate_tray_item,
            tray_context_menu,
            power_action
        ])
        .setup(|app| {
            setup_panel(app)?;
            setup_control_center(app)?;
            setup_system_menu(app)?;
            tray::start();
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("运行 Yimi 顶栏时出错");
}
