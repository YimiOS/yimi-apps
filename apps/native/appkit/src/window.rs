//! [`YimiWindow`]：带标题栏和内容区的主窗口。

use libadwaita::gtk;
use libadwaita::prelude::*;

use crate::app::YimiApp;

/// 应用主窗口。
///
/// 结构是 `AdwApplicationWindow` → `AdwToolbarView` → (`AdwHeaderBar`, content)。
/// 应用只把内容塞进 [`YimiWindow::set_content`]，不要自己再套一层窗口。
pub struct YimiWindow {
    window: libadwaita::ApplicationWindow,
    header: libadwaita::HeaderBar,
    toolbar: libadwaita::ToolbarView,
}

impl YimiWindow {
    pub fn new(app: &YimiApp, title: &str) -> Self {
        let window = libadwaita::ApplicationWindow::builder()
            .application(app.application())
            .title(title)
            .default_width(880)
            .default_height(600)
            .build();
        window.add_css_class("yimi-window");

        let header = libadwaita::HeaderBar::new();
        let toolbar = libadwaita::ToolbarView::new();
        toolbar.add_top_bar(&header);
        window.set_content(Some(&toolbar));

        // GApplication 需要反向域名 id；Wayland 的 app_id 仍使用短名，
        // 让 Dock/Search 按 `yimi-<name>` 匹配。GTK 默认会把两者设成同一个
        // 值，所以 realize 时显式覆盖（GDK 的公开 Wayland API）。
        let wayland_app_id = app.app_id().to_string();
        {
            let wayland_app_id = wayland_app_id.clone();
            window.connect_realize(move |window| {
                apply_wayland_app_id(window.upcast_ref::<gtk::Window>(), &wayland_app_id);
            });
        }
        window.connect_map(move |window| {
            apply_wayland_app_id(window.upcast_ref::<gtk::Window>(), &wayland_app_id);
        });

        let close_action = libadwaita::gio::SimpleAction::new("close", None);
        let close_window = window.clone();
        close_action.connect_activate(move |_, _| {
            close_window.close();
        });
        window.add_action(&close_action);
        app.application()
            .set_accels_for_action("win.close", &["<primary>w"]);

        Self {
            window,
            header,
            toolbar,
        }
    }

    pub fn window(&self) -> &libadwaita::ApplicationWindow {
        &self.window
    }

    pub fn header(&self) -> &libadwaita::HeaderBar {
        &self.header
    }

    pub fn toolbar(&self) -> &libadwaita::ToolbarView {
        &self.toolbar
    }

    /// 设置主内容区。
    pub fn set_content(&self, content: &impl IsA<gtk::Widget>) {
        self.toolbar.set_content(Some(content));
    }

    /// 在顶部标题栏下方再加一条工具栏/搜索栏。
    pub fn add_top_bar(&self, widget: &impl IsA<gtk::Widget>) {
        self.toolbar.add_top_bar(widget);
    }

    pub fn set_title(&self, title: &str) {
        self.window.set_title(Some(title));
    }

    pub fn set_default_size(&self, width: i32, height: i32) {
        self.window.set_default_size(width, height);
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn close(&self) {
        self.window.close();
    }
}

/// 把 Wayland 的 xdg_toplevel app_id 设成短名，供使用普通 GTK 窗口的应用复用。
///
/// 非 Wayland 后端（X11/嵌套 headless）直接跳过；函数是 GDK 的公开 API。
#[cfg(target_os = "linux")]
pub fn apply_wayland_app_id(window: &gtk::Window, app_id: &str) {
    use libadwaita::glib::translate::ToGlibPtr;

    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    if display.type_().name() != "GdkWaylandDisplay" {
        return;
    }
    let Some(surface) = window.surface() else {
        return;
    };
    let Ok(app_id) = std::ffi::CString::new(app_id) else {
        return;
    };

    unsafe extern "C" {
        fn gdk_wayland_toplevel_set_application_id(
            toplevel: *mut gtk::gdk::ffi::GdkToplevel,
            application_id: *const std::os::raw::c_char,
        );
    }
    // GdkToplevel 是 GdkSurface 上的接口，实例指针相同；GDK_TOPLEVEL() 也是纯 cast。
    let surface_ptr: *mut gtk::gdk::ffi::GdkSurface = surface.to_glib_none().0;
    unsafe {
        gdk_wayland_toplevel_set_application_id(surface_ptr.cast(), app_id.as_ptr());
    }
    tracing::debug!(app_id = %app_id.to_string_lossy(), "设置 Wayland app_id");
}

#[cfg(not(target_os = "linux"))]
pub fn apply_wayland_app_id(_window: &gtk::Window, _app_id: &str) {}
