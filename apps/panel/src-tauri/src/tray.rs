//! StatusNotifierItem tray host.
//!
//! Linux tray apps register with `org.kde.StatusNotifierWatcher`; this module owns
//! that watcher when no other desktop provides one, tracks the registered items and
//! exposes a small snapshot to the WebView.  The actual DBus loop runs on a
//! dedicated thread so Tauri's GTK main loop never blocks on a tray app.

use base64::Engine;
use dbus::{
    arg::{PropMap, RefArg, Variant},
    blocking::{
        stdintf::org_freedesktop_dbus::{Properties, RequestNameReply},
        Connection,
    },
    channel::Sender,
    message::{MatchRule, Message},
};
use gtk::prelude::*;
use serde::Serialize;
use std::{
    sync::{mpsc, Arc, Mutex, OnceLock},
    time::Duration,
};

const ICON_SIZE: i32 = 18;
const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const WATCHER_IFACE: &str = "org.kde.StatusNotifierWatcher";
const ITEM_IFACE: &str = "org.kde.StatusNotifierItem";
const PROPERTIES_IFACE: &str = "org.freedesktop.DBus.Properties";

#[derive(Clone, Debug, Serialize)]
pub struct TrayItem {
    /// Stable key used for later Activate/ContextMenu calls.
    pub name: String,
    pub id: String,
    pub title: String,
    pub status: String,
    /// PNG data URL, when the item's icon could be resolved.
    pub icon: Option<String>,
    pub item_is_menu: bool,
}

#[derive(Clone, Debug)]
struct Registration {
    service: String,
    path: String,
}

#[derive(Clone)]
struct IconPixmap {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

#[derive(Clone)]
struct RawItem {
    service: String,
    path: String,
    name: String,
    id: String,
    title: String,
    status: String,
    icon_name: String,
    icon_theme_path: String,
    icon_pixmap: Vec<IconPixmap>,
    item_is_menu: bool,
}

struct Shared {
    registrations: Vec<Registration>,
    items: Vec<RawItem>,
    error: Option<String>,
}

static TRAY: OnceLock<Arc<Mutex<Shared>>> = OnceLock::new();

/// Start the tray watcher once for the lifetime of the panel process.
pub fn start() {
    let shared = Arc::new(Mutex::new(Shared {
        registrations: Vec::new(),
        items: Vec::new(),
        error: None,
    }));
    let _ = TRAY.set(shared.clone());

    let (ready_tx, ready_rx) = mpsc::channel();
    std::thread::spawn(move || run_watcher(shared, ready_tx));

    match ready_rx.recv_timeout(Duration::from_secs(2)) {
        Ok(Ok(())) => {}
        Ok(Err(err)) => {
            if let Some(shared) = TRAY.get() {
                set_error(shared, format!("系统托盘不可用: {err}"));
            }
        }
        Err(err) => {
            if let Some(shared) = TRAY.get() {
                set_error(shared, format!("系统托盘启动超时: {err}"));
            }
        }
    }
}

fn run_watcher(shared: Arc<Mutex<Shared>>, ready: mpsc::Sender<Result<(), String>>) {
    let conn = match Connection::new_session() {
        Ok(conn) => conn,
        Err(err) => {
            let _ = ready.send(Err(err.to_string()));
            return;
        }
    };
    match conn.request_name(WATCHER_NAME, false, false, false) {
        Ok(RequestNameReply::PrimaryOwner) | Ok(RequestNameReply::AlreadyOwner) => {}
        Ok(reply) => {
            let _ = ready.send(Err(format!("无法接管 StatusNotifierWatcher: {reply:?}")));
            return;
        }
        Err(err) => {
            let _ = ready.send(Err(err.to_string()));
            return;
        }
    }

    let watcher_shared = shared.clone();
    if let Err(err) = conn.add_match(
        MatchRule::new_method_call()
            .with_path(WATCHER_PATH)
            .with_interface(WATCHER_IFACE),
        move |_: (), conn: &Connection, msg: &Message| {
            handle_watcher_call(conn, msg, &watcher_shared);
            true
        },
    ) {
        let _ = ready.send(Err(err.to_string()));
        return;
    }

    let properties_shared = shared.clone();
    if let Err(err) = conn.add_match(
        MatchRule::new_method_call()
            .with_path(WATCHER_PATH)
            .with_interface(PROPERTIES_IFACE),
        move |_: (), conn: &Connection, msg: &Message| {
            handle_properties_call(conn, msg, &properties_shared);
            true
        },
    ) {
        let _ = ready.send(Err(err.to_string()));
        return;
    }

    emit_signal(&conn, "StatusNotifierHostRegistered", None);
    let _ = ready.send(Ok(()));

    loop {
        match conn.process(Duration::from_millis(200)) {
            Ok(_) => {}
            Err(err) => {
                set_error(&shared, format!("系统托盘 DBus 已断开: {err}"));
                return;
            }
        }
    }
}

fn handle_watcher_call(conn: &Connection, msg: &Message, shared: &Arc<Mutex<Shared>>) {
    let member = msg
        .member()
        .map(|value| value.to_string())
        .unwrap_or_default();
    match member.as_str() {
        "RegisterStatusNotifierItem" => {
            let Some(argument) = msg.get1::<String>() else {
                return;
            };
            let Some(sender) = msg.sender() else {
                return;
            };
            let sender = sender.to_string();
            let registration = if argument.starts_with('/') {
                // libappindicator registers an object path on its unique name.
                Registration {
                    service: sender.clone(),
                    path: argument.clone(),
                }
            } else {
                Registration {
                    service: argument.clone(),
                    path: "/StatusNotifierItem".to_string(),
                }
            };

            if let Ok(mut state) = shared.lock() {
                if !state.registrations.iter().any(|existing| {
                    existing.service == registration.service && existing.path == registration.path
                }) {
                    state.registrations.push(registration.clone());
                }
            }

            let _ = conn.send(msg.method_return());
            emit_signal(
                conn,
                "StatusNotifierItemRegistered",
                Some(&registration.service),
            );
        }
        "RegisterStatusNotifierHost" => {
            let _ = conn.send(msg.method_return());
            emit_signal(conn, "StatusNotifierHostRegistered", None);
        }
        _ => {}
    }
}

fn handle_properties_call(conn: &Connection, msg: &Message, shared: &Arc<Mutex<Shared>>) {
    let member = msg
        .member()
        .map(|value| value.to_string())
        .unwrap_or_default();
    match member.as_str() {
        "Get" => {
            let (interface, property) = msg.get2::<String, String>();
            if interface.as_deref() != Some(WATCHER_IFACE) {
                return;
            }
            let Some(property) = property else {
                return;
            };
            let Some(value) = property_value(&property, shared) else {
                return;
            };
            let _ = conn.send(msg.method_return().append1(value));
        }
        "GetAll" => {
            let interface = msg.get1::<String>();
            if interface.as_deref() != Some(WATCHER_IFACE) {
                return;
            }
            let mut properties: PropMap = PropMap::new();
            for property in [
                "RegisteredStatusNotifierItems",
                "IsStatusNotifierHostRegistered",
                "ProtocolVersion",
            ] {
                if let Some(value) = property_value(property, shared) {
                    properties.insert(property.to_string(), value);
                }
            }
            let _ = conn.send(msg.method_return().append1(properties));
        }
        _ => {}
    }
}

fn property_value(property: &str, shared: &Arc<Mutex<Shared>>) -> Option<Variant<Box<dyn RefArg>>> {
    match property {
        "RegisteredStatusNotifierItems" => {
            let state = shared.lock().ok()?;
            let mut services: Vec<String> = state
                .registrations
                .iter()
                .map(|registration| registration.service.clone())
                .collect();
            services.sort();
            services.dedup();
            Some(Variant(Box::new(services)))
        }
        "IsStatusNotifierHostRegistered" => Some(Variant(Box::new(true))),
        "ProtocolVersion" => Some(Variant(Box::new(0i32))),
        _ => None,
    }
}

fn emit_signal(conn: &Connection, member: &str, argument: Option<&str>) {
    let Ok(signal) = Message::new_signal(WATCHER_PATH, WATCHER_IFACE, member) else {
        return;
    };
    let signal = match argument {
        Some(argument) => signal.append1(argument),
        None => signal,
    };
    let _ = conn.send(signal);
}

fn set_error(shared: &Arc<Mutex<Shared>>, message: String) {
    eprintln!("[yimi-panel] {message}");
    if let Ok(mut state) = shared.lock() {
        state.error = Some(message);
    }
}

/// Snapshot for the WebView; item properties are queried at each registered path.
pub fn items() -> Result<Vec<TrayItem>, String> {
    let shared = TRAY.get().ok_or_else(|| "系统托盘尚未启动".to_string())?;
    let registrations = {
        let state = shared
            .lock()
            .map_err(|_| "系统托盘状态锁失败".to_string())?;
        state.registrations.clone()
    };

    if registrations.is_empty() {
        return Ok(Vec::new());
    }

    let conn = Connection::new_session().map_err(|err| err.to_string())?;
    let mut items: Vec<RawItem> = Vec::new();
    let mut alive: Vec<Registration> = Vec::new();
    for registration in registrations {
        if let Some(item) = query_item(&conn, &registration) {
            alive.push(registration);
            items.push(item);
        }
    }
    items.sort_by(|a, b| a.title.cmp(&b.title).then_with(|| a.id.cmp(&b.id)));

    {
        let mut state = shared
            .lock()
            .map_err(|_| "系统托盘状态锁失败".to_string())?;
        state.registrations = alive;
        state.items = items.clone();
    }

    Ok(items
        .into_iter()
        .map(|item| {
            let icon = resolve_icon(&item);
            TrayItem {
                name: item.name,
                id: item.id,
                title: item.title,
                status: item.status,
                icon,
                item_is_menu: item.item_is_menu,
            }
        })
        .collect())
}

fn query_item(conn: &Connection, registration: &Registration) -> Option<RawItem> {
    let proxy = conn.with_proxy(
        registration.service.as_str(),
        registration.path.as_str(),
        Duration::from_millis(700),
    );
    let id: String = proxy.get(ITEM_IFACE, "Id").ok()?;
    let title: String = proxy.get(ITEM_IFACE, "Title").unwrap_or_default();
    let status: String = proxy
        .get(ITEM_IFACE, "Status")
        .unwrap_or_else(|_| "Passive".to_string());
    let icon_name: String = proxy.get(ITEM_IFACE, "IconName").unwrap_or_default();
    let icon_theme_path: String = proxy.get(ITEM_IFACE, "IconThemePath").unwrap_or_default();
    let pixmaps: Vec<(i32, i32, Vec<u8>)> = proxy.get(ITEM_IFACE, "IconPixmap").unwrap_or_default();
    let item_is_menu: bool = proxy.get(ITEM_IFACE, "ItemIsMenu").unwrap_or(false);

    let icon_pixmap = pixmaps
        .into_iter()
        .map(|(width, height, data)| IconPixmap {
            width,
            height,
            data,
        })
        .collect();

    Some(RawItem {
        service: registration.service.clone(),
        path: registration.path.clone(),
        name: format!("{}:{}", registration.service, registration.path),
        id: id.clone(),
        title: if title.is_empty() { id } else { title },
        status,
        icon_name,
        icon_theme_path,
        icon_pixmap,
        item_is_menu,
    })
}

pub fn activate(name: String, x: i32, y: i32) -> Result<(), String> {
    call_item(name, "Activate", (x, y))
}

pub fn context_menu(name: String, x: i32, y: i32) -> Result<(), String> {
    call_item(name, "ContextMenu", (x, y))
}

fn call_item(name: String, method: &str, args: (i32, i32)) -> Result<(), String> {
    let item = lookup_item(&name).ok_or_else(|| "托盘项已失效".to_string())?;
    let conn = Connection::new_session().map_err(|err| err.to_string())?;
    let proxy = conn.with_proxy(
        item.service.as_str(),
        item.path.as_str(),
        Duration::from_millis(900),
    );
    proxy
        .method_call(ITEM_IFACE, method, args)
        .map_err(|err| format!("托盘项操作失败: {err}"))
}

fn lookup_item(name: &str) -> Option<RawItem> {
    let shared = TRAY.get()?;
    let state = shared.lock().ok()?;
    state.items.iter().find(|item| item.name == name).cloned()
}

fn resolve_icon(item: &RawItem) -> Option<String> {
    if let Some(pixmap) = largest_pixmap(&item.icon_pixmap) {
        if let Some(icon) = pixmap_data_url(pixmap) {
            return Some(icon);
        }
    }

    if item.icon_name.starts_with('/') {
        if let Ok(pixbuf) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(
            item.icon_name.as_str(),
            ICON_SIZE,
            ICON_SIZE,
            true,
        ) {
            return pixbuf_data_url(&pixbuf);
        }
    }

    if !item.icon_name.is_empty() {
        let theme = gtk::IconTheme::default()?;
        if !item.icon_theme_path.is_empty() {
            theme.append_search_path(item.icon_theme_path.as_str());
        }
        if let Ok(Some(pixbuf)) = theme.load_icon(
            item.icon_name.as_str(),
            ICON_SIZE,
            gtk::IconLookupFlags::empty(),
        ) {
            return pixbuf_data_url(&pixbuf);
        }
    }

    None
}

fn largest_pixmap(pixmaps: &[IconPixmap]) -> Option<&IconPixmap> {
    pixmaps
        .iter()
        .filter(|pixmap| {
            pixmap.width > 0
                && pixmap.height > 0
                && pixmap.data.len() >= (pixmap.width * pixmap.height * 4) as usize
        })
        .max_by_key(|pixmap| pixmap.width * pixmap.height)
}

fn pixmap_data_url(pixmap: &IconPixmap) -> Option<String> {
    let width = pixmap.width;
    let height = pixmap.height;
    let buf =
        gtk::gdk_pixbuf::Pixbuf::new(gtk::gdk_pixbuf::Colorspace::Rgb, true, 8, width, height)?;

    for y in 0..height {
        for x in 0..width {
            let offset = ((y * width + x) * 4) as usize;
            // StatusNotifierItem pixmaps are ARGB32 in network byte order.
            let (alpha, red, green, blue) = (
                pixmap.data[offset],
                pixmap.data[offset + 1],
                pixmap.data[offset + 2],
                pixmap.data[offset + 3],
            );
            buf.put_pixel(x as u32, y as u32, red, green, blue, alpha);
        }
    }

    pixbuf_data_url(&buf)
}

fn pixbuf_data_url(pixbuf: &gtk::gdk_pixbuf::Pixbuf) -> Option<String> {
    let visible = lighten_dark_icon(pixbuf);
    let png = visible.save_to_bufferv("png", &[]).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

/// Symbolic tray icons are often solid black, which disappears on the dark
/// panel. If every opaque pixel is dark, redraw the icon in a light tint while
/// preserving its alpha; colored icons (pixmaps or colored themes) are kept.
fn lighten_dark_icon(pixbuf: &gtk::gdk_pixbuf::Pixbuf) -> gtk::gdk_pixbuf::Pixbuf {
    let width = pixbuf.width();
    let height = pixbuf.height();
    let channels = pixbuf.n_channels() as usize;
    let rowstride = pixbuf.rowstride() as usize;
    let has_alpha = pixbuf.has_alpha();
    let data = pixbuf.read_pixel_bytes();
    let bytes = data.as_ref();
    let mut brightest = 0u8;

    for y in 0..height as usize {
        for x in 0..width as usize {
            let offset = y * rowstride + x * channels;
            if has_alpha && bytes[offset + 3] == 0 {
                continue;
            }
            brightest = brightest.max(bytes[offset]);
            if channels > 2 {
                brightest = brightest.max(bytes[offset + 1]).max(bytes[offset + 2]);
            }
        }
    }

    if brightest >= 64 {
        return pixbuf.clone();
    }

    let visible = pixbuf.copy().unwrap_or_else(|| pixbuf.clone());
    for y in 0..height {
        for x in 0..width {
            let offset = y as usize * rowstride + x as usize * channels;
            let alpha = if has_alpha { bytes[offset + 3] } else { 255 };
            if alpha > 0 {
                visible.put_pixel(x as u32, y as u32, 232, 236, 244, alpha);
            }
        }
    }
    visible
}
