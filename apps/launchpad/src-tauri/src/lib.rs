// Yimi Launchpad：全屏应用网格 overlay。
//
// 与 Launcher 共用 yimi-desktop-index，避免出现第二份 .desktop 解析器。
use gtk::prelude::*;
use gtk_layer_shell::{Edge, Layer, LayerShell};
use serde::Serialize;
use std::process::Command;
use std::sync::Mutex;
use tauri::Manager;

mod layout;
mod single_instance;

#[derive(Serialize, Clone)]
struct LaunchpadApp {
    id: String,
    kind: String,
    name: String,
    comment: String,
    terminal: bool,
    icon_data: Option<String>,
}

static APP_CACHE: Mutex<Option<Vec<LaunchpadApp>>> = Mutex::new(None);

fn niri_bin() -> String {
    std::env::var("YIMI_NIRI_BIN").unwrap_or_else(|_| "niri".to_string())
}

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
fn list_apps() -> Vec<LaunchpadApp> {
    if let Some(cached) = APP_CACHE.lock().ok().and_then(|cache| cache.clone()) {
        return cached;
    }

    let apps: Vec<LaunchpadApp> = yimi_desktop_index::list_apps()
        .into_iter()
        .filter(|app| app.id != "mapp:org.yimi.Launchpad")
        .map(|app| {
            let icon_data = yimi_desktop_index::resolve_icon(&app.icon, 64);
            LaunchpadApp {
                id: app.id,
                kind: app.kind,
                name: app.name,
                comment: app.comment,
                terminal: app.terminal,
                icon_data,
            }
        })
        .collect();

    if let Ok(mut cache) = APP_CACHE.lock() {
        *cache = Some(apps.clone());
    }
    apps
}

#[tauri::command]
fn load_layout() -> Result<layout::Layout, String> {
    layout::load()
}

#[tauri::command]
fn save_layout(layout: layout::Layout) -> Result<(), String> {
    layout::save(&layout)
}

#[tauri::command]
fn launch_app(app: tauri::AppHandle, id: String) -> Result<(), String> {
    yimi_desktop_index::launch(&id)?;
    // The layer-shell window was moved out of Tauri's window manager, so
    // AppHandle::exit can leave the GTK main loop running. Launchpad is a
    // short-lived overlay; terminate the process after the child is spawned.
    app.exit(0);
    std::process::exit(0);
}

#[tauri::command]
fn close_launchpad(app: tauri::AppHandle) {
    app.exit(0);
}

#[allow(deprecated)]
fn setup_launchpad(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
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
    window.set_title("Yimi Launchpad");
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

    let (width, height) = niri_output_size().unwrap_or_else(|| {
        gtk::gdk::Display::default()
            .and_then(|display| display.primary_monitor())
            .map(|monitor| {
                let geometry = monitor.geometry();
                let scale = monitor.scale_factor().max(1);
                (geometry.width() / scale, geometry.height() / scale)
            })
            .unwrap_or((1920, 1080))
    });
    // niri 已经把顶栏的 exclusive zone 排除在可用区域外；这里再为顶栏
    // (36px) 与底部 Dock (68px) 预留，避免 Overlay 盖住 Dock。
    let surface_height = (height - 36 - 68).max(240);
    window.set_default_size(width, surface_height);
    window.set_size_request(width, surface_height);
    window.set_height_request(surface_height);

    window.init_layer_shell();
    window.set_namespace("yimi-launchpad");
    window.set_layer(Layer::Overlay);
    window.set_anchor(Edge::Top, true);
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Right, true);
    window.set_exclusive_zone(0);
    window.set_keyboard_interactivity(true);

    window.show_all();
    window.present();
    vbox.grab_focus();

    std::mem::forget(window);
    Ok(())
}

pub fn run() {
    // Clicking the Dock icon while Launchpad is open closes the existing
    // overlay instead of stacking a second layer-shell surface.
    let _lock = match single_instance::claim() {
        Ok(Some(lock)) => lock,
        Ok(None) => return,
        Err(err) => {
            eprintln!("Yimi Launchpad 单实例检查失败: {err}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            niri_ipc,
            list_apps,
            load_layout,
            save_layout,
            launch_app,
            close_launchpad
        ])
        .setup(|app| {
            setup_launchpad(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("运行 Yimi Launchpad 时出错");
}
