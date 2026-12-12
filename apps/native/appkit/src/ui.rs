//! 通用 UI 小件：空状态、错误横幅、确认框、文件选择、关于、动作。
//!
//! 这些都只是“少写几行样板”，不包含业务判断。按钮文案由应用传入；
//! 当前统一中文（gettext 接口见 [`crate::i18n`]）。

use std::path::PathBuf;
use std::rc::Rc;

use libadwaita::gtk;
use libadwaita::prelude::*;

/// 空状态页（图标 + 标题 + 说明）。
pub fn empty_state(title: &str, description: &str) -> libadwaita::StatusPage {
    libadwaita::StatusPage::builder()
        .title(title)
        .description(description)
        .icon_name("folder-open-symbolic")
        .build()
}

/// 已展开的错误横幅；应用把它插到内容顶部即可。
pub fn error_banner(message: &str) -> libadwaita::Banner {
    let banner = libadwaita::Banner::new(message);
    banner.set_revealed(true);
    banner
}

/// 二次确认对话框；只有点确认才执行 `on_confirm`。
pub fn confirm(
    parent: &impl IsA<gtk::Widget>,
    heading: &str,
    body: &str,
    confirm_label: &str,
    on_confirm: impl Fn() + 'static,
) {
    let dialog = libadwaita::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("cancel", "取消");
    dialog.add_response("confirm", confirm_label);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    yimi_gtk::style_confirmation_dialog(&dialog);

    let callback = Rc::new(on_confirm);
    dialog.connect_response(None, move |dialog: &libadwaita::AlertDialog, response| {
        if response == "confirm" {
            callback();
        }
        dialog.close();
    });
    dialog.present(Some(parent));
}

/// 选择一个已有文件；取消时什么也不做。
pub fn open_file(parent: &impl IsA<gtk::Window>, title: &str, on_file: impl Fn(PathBuf) + 'static) {
    let dialog = gtk::FileDialog::builder().title(title).build();
    let callback = Rc::new(on_file);
    dialog.open(
        Some(parent),
        None::<&libadwaita::gio::Cancellable>,
        move |result| {
            if let Ok(file) = result {
                if let Some(path) = file.path() {
                    callback(path);
                }
            }
        },
    );
}

/// 关于对话框。
pub fn show_about(
    parent: &impl IsA<gtk::Widget>,
    app_name: &str,
    version: &str,
    icon: &str,
    website: Option<&str>,
) {
    let mut builder = libadwaita::AboutDialog::builder()
        .application_name(app_name)
        .application_icon(icon)
        .version(version)
        .license_type(gtk::License::MitX11);
    if let Some(website) = website {
        builder = builder.website(website);
    }
    let dialog = builder.build();
    dialog.present(Some(parent));
}

/// 注册应用级动作；`accel` 例如 `"<primary>q"`。
pub fn add_app_action(
    app: &libadwaita::Application,
    name: &str,
    accel: Option<&str>,
    callback: impl Fn() + 'static,
) {
    let action = libadwaita::gio::SimpleAction::new(name, None);
    action.connect_activate(move |_, _| callback());
    app.add_action(&action);
    if let Some(accel) = accel {
        app.set_accels_for_action(&format!("app.{name}"), &[accel]);
    }
}

/// 注册窗口级动作；`accel` 例如 `"<primary>f"`。
pub fn add_window_action(
    window: &impl IsA<gtk::ApplicationWindow>,
    name: &str,
    accel: Option<&str>,
    callback: impl Fn() + 'static,
) {
    let window = window.as_ref();
    let action = libadwaita::gio::SimpleAction::new(name, None);
    action.connect_activate(move |_, _| callback());
    window.add_action(&action);
    if let Some(accel) = accel {
        if let Some(app) = window.application() {
            app.set_accels_for_action(&format!("win.{name}"), &[accel]);
        }
    }
}

/// Native tab behavior with the shared Yimi tab-strip appearance.
pub fn tab_bar(view: &libadwaita::TabView) -> libadwaita::TabBar {
    let bar = libadwaita::TabBar::new();
    bar.set_view(Some(view));
    bar.set_autohide(false);
    bar.set_expand_tabs(false);
    bar.add_css_class("yimi-tab-bar");
    bar
}

/// Destructive confirmation defaults to cancel. Caller owns response handling.
pub fn destructive_confirmation(
    heading: &str,
    body: &str,
    confirm_label: &str,
) -> libadwaita::AlertDialog {
    let dialog = libadwaita::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("cancel", "取消");
    dialog.add_response("confirm", confirm_label);
    dialog.set_response_appearance("confirm", libadwaita::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    yimi_gtk::style_confirmation_dialog(&dialog);
    dialog
}
