//! Yimi 原生应用骨架（GTK4 + libadwaita）。
//!
//! 每个应用只写业务，下面这些重复的东西由 appkit 提供：
//!
//! - [`YimiApp`]：应用入口、单实例、`--version`/`--help`、日志、CSS、深色主题。
//! - [`YimiWindow`]：`AdwApplicationWindow` + `AdwToolbarView` + `AdwHeaderBar`。
//! - [`Config`]：`~/.config/yimi/<app>/config.toml`，TOML、schema 版本、原子写。
//! - [`logging`]：stderr + `~/.local/state/yimi/<app>/log`。
//! - [`ui`]：空状态、错误横幅、确认对话框、文件选择、关于、动作/快捷键。
//!
//! 业务逻辑、系统调用、数据模型不要放进 appkit。
//!
//! 许可证：MIT。

pub mod app;
pub mod config;
pub mod error;
pub mod i18n;
pub mod logging;
pub mod ui;
pub mod window;

pub use app::YimiApp;
pub use config::Config;
pub use error::{Error, Result};
pub use window::YimiWindow;

// 让应用只依赖 appkit 就能写 GTK/Adw 代码，避免版本漂移。
pub use gtk;
pub use libadwaita as adw;

/// 常用导入：`use yimi_appkit::prelude::*;`
pub mod prelude {
    pub use crate::{Config, Error, Result, YimiApp, YimiWindow};
    pub use libadwaita::prelude::*;
}

/// Shared TDesign GTK primitives.
pub use yimi_gtk as components;
