//! [`YimiApp`]：所有原生应用的入口。
//!
//! ```no_run
//! use yimi_appkit::{YimiApp, YimiWindow};
//!
//! fn main() {
//!     YimiApp::new("yimi-hello", "Yimi Hello")
//!         .version(env!("CARGO_PKG_VERSION"))
//!         .run(|app| {
//!             let window = YimiWindow::new(app, "Yimi Hello");
//!             window.present();
//!         });
//! }
//! ```

use std::sync::Once;

use libadwaita::prelude::*;

use crate::window::YimiWindow;
use crate::{logging, ui};

static THEME: Once = Once::new();

/// 应用入口。
///
/// GTK 的 `GApplication` 自带单实例：第二次启动会把 `activate` 发给已有进程。
/// 本类型在已有窗口时只 `present()`，不会重复建窗口。
#[derive(Clone)]
pub struct YimiApp {
    app: libadwaita::Application,
    app_id: String,
    /// 去掉 `yimi-` 前缀后的名字，用于 `~/.config/yimi/<name>` 等路径。
    name: String,
    title: String,
    version: String,
}

impl YimiApp {
    /// `app_id` 是 Wayland 短名（如 `yimi-terminal`），不是 D-Bus 反向域名。
    pub fn new(app_id: impl Into<String>, title: impl Into<String>) -> Self {
        Self::new_with_flags(app_id, title, libadwaita::gio::ApplicationFlags::FLAGS_NONE)
    }

    /// 每个进程一个实例（终端等需要多开窗口的应用用）。
    pub fn new_non_unique(app_id: impl Into<String>, title: impl Into<String>) -> Self {
        Self::new_with_flags(app_id, title, libadwaita::gio::ApplicationFlags::NON_UNIQUE)
    }

    /// 完整入口：自定义 `GApplicationFlags`。
    pub fn new_with_flags(
        app_id: impl Into<String>,
        title: impl Into<String>,
        flags: libadwaita::gio::ApplicationFlags,
    ) -> Self {
        let app_id = app_id.into();
        let name = app_id.strip_prefix("yimi-").unwrap_or(&app_id).to_string();
        let dbus_id = dbus_application_id(&app_id);
        let app = libadwaita::Application::builder()
            .application_id(dbus_id)
            .flags(flags)
            .build();
        Self {
            app,
            app_id,
            name,
            title: title.into(),
            version: "0.1.0".to_string(),
        }
    }

    /// 设置 `--version` 输出的版本号；应用应传自己的 `CARGO_PKG_VERSION`。
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    pub fn application(&self) -> &libadwaita::Application {
        &self.app
    }

    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    /// `yimi-` 前缀之后的名字，用于配置/状态目录。
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn version_string(&self) -> &str {
        &self.version
    }

    /// 建一个使用应用标题的窗口。
    pub fn window(&self) -> YimiWindow {
        YimiWindow::new(self, &self.title)
    }

    /// 跑 GTK 主循环。
    ///
    /// `build` 在第一次 `activate` 时调用；如果已有窗口（单实例第二次启动），
    /// 只会把已有窗口提到前面。
    pub fn run<F>(self, build: F) -> gtk::glib::ExitCode
    where
        F: Fn(&YimiApp) + 'static,
    {
        let args: Vec<String> = std::env::args().collect();
        self.run_with_gtk_args(&args, build)
    }

    /// 跑主循环，但只把 `gtk_args` 交给 GApplication。
    ///
    /// 应用自有参数（例如终端的 `-e`）必须先由应用解析并从 `gtk_args` 里去掉，
    /// 否则 GTK 会报 “unknown option”。`--version`/`--help` 仍然从真实
    /// 命令行判断，并在 GTK 初始化前退出。
    pub fn run_with_gtk_args<F>(self, gtk_args: &[String], build: F) -> gtk::glib::ExitCode
    where
        F: Fn(&YimiApp) + 'static,
    {
        if let Some(code) = self.handle_cli() {
            return code;
        }

        logging::init(&self.name);
        // Wayland 的 app_id 用短名（Dock/Search 按它匹配），D-Bus 用反向域名。
        libadwaita::glib::set_prgname(Some(self.app_id.as_str()));
        tracing::debug!(app_id = %self.app_id, version = %self.version, "启动");

        self.app.connect_startup(|_| {
            THEME.call_once(|| {
                install_theme();
            });
        });

        let quit_app = self.app.clone();
        ui::add_app_action(&self.app, "quit", Some("<primary>q"), move || {
            quit_app.quit();
        });

        let app = self.app.clone();
        let app_id = self.app_id.clone();
        let name = self.name.clone();
        let title = self.title.clone();
        let version = self.version.clone();
        self.app.connect_activate(move |_| {
            if let Some(window) = app.active_window() {
                window.present();
                return;
            }
            let yimi = YimiApp {
                app: app.clone(),
                app_id: app_id.clone(),
                name: name.clone(),
                title: title.clone(),
                version: version.clone(),
            };
            build(&yimi);
        });

        self.app.run_with_args(gtk_args)
    }

    /// `--version` / `--help` 在 GTK 初始化前处理，保证无显示环境也能用。
    fn handle_cli(&self) -> Option<gtk::glib::ExitCode> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.iter().any(|arg| arg == "--version" || arg == "-V") {
            println!("{} {}", self.app_id, self.version);
            return Some(gtk::glib::ExitCode::SUCCESS);
        }
        if args.iter().any(|arg| arg == "--help" || arg == "-h") {
            let program = std::env::args()
                .next()
                .and_then(|arg| {
                    std::path::Path::new(&arg)
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| self.app_id.clone());
            println!("{} ({}) {}", self.title, self.app_id, self.version);
            println!();
            println!("用法: {program} [选项]");
            println!();
            println!("选项:");
            println!("  -h, --help     显示本帮助");
            println!("  -V, --version  显示版本");
            return Some(gtk::glib::ExitCode::SUCCESS);
        }
        None
    }
}

fn install_theme() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let manager = libadwaita::StyleManager::default();
    manager.set_color_scheme(libadwaita::ColorScheme::PreferDark);
    let theme = |dark| {
        if dark {
            yimi_gtk::Theme::Dark
        } else {
            yimi_gtk::Theme::Light
        }
    };
    let provider = yimi_gtk::ThemeProvider::new(&display, theme(manager.is_dark()));
    manager.connect_dark_notify(move |manager| {
        provider.set_theme(theme(manager.is_dark()));
    });
}

/// GApplication id 必须是合法的反向域名；`yimi-terminal` 这类短名不能直接用。
///
/// 已经带点的 id 原样使用；否则派生 `dev.yimi.<CamelCase>`，例如
/// `yimi-appkit-demo` → `dev.yimi.AppkitDemo`。Wayland 的 app_id 仍由
/// [`libadwaita::glib::set_prgname`] 设置为短名。
fn dbus_application_id(app_id: &str) -> String {
    if app_id.contains('.') {
        return app_id.to_string();
    }
    let short = app_id.strip_prefix("yimi-").unwrap_or(app_id);
    let mut id = String::from("dev.yimi.");
    let mut upper = true;
    for ch in short.chars() {
        if ch == '-' || ch == '_' || ch == '.' {
            upper = true;
            continue;
        }
        if upper {
            id.extend(ch.to_uppercase());
            upper = false;
        } else {
            id.push(ch);
        }
    }
    if id.ends_with('.') {
        id.push_str("App");
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dbus_ids_are_reverse_dns() {
        assert_eq!(dbus_application_id("yimi-terminal"), "dev.yimi.Terminal");
        assert_eq!(
            dbus_application_id("yimi-appkit-demo"),
            "dev.yimi.AppkitDemo"
        );
        assert_eq!(dbus_application_id("dev.yimi.Custom"), "dev.yimi.Custom");
    }
}
