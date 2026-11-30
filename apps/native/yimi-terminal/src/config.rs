//! Yimi 终端配置。
//!
//! 文件路径：`~/.config/yimi/terminal/config.toml`，由 appkit 的 `Config`
//! 包在 `[config]` 表下：`[config.font]`、`[config.colors]` 等。
//! 缺失字段用内置默认值；未知字段忽略。

use serde::{Deserialize, Serialize};

/// 完整配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalConfig {
    pub font: FontConfig,
    pub window: WindowConfig,
    pub scrollback: ScrollbackConfig,
    pub cursor: CursorConfig,
    pub colors: ColorsConfig,
    pub behavior: BehaviorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FontConfig {
    pub family: String,
    pub size: f64,
    pub use_system_monospace: bool,
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: "Monospace".to_string(),
            size: 12.0,
            use_system_monospace: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub columns: u32,
    pub rows: u32,
    pub padding: u32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            columns: 100,
            rows: 30,
            padding: 8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScrollbackConfig {
    pub lines: u32,
}

impl Default for ScrollbackConfig {
    fn default() -> Self {
        Self { lines: 10_000 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CursorConfig {
    /// `block` | `ibeam` | `underline`
    pub shape: String,
    pub blink: bool,
}

impl Default for CursorConfig {
    fn default() -> Self {
        Self {
            shape: "block".to_string(),
            blink: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorsConfig {
    pub foreground: String,
    pub background: String,
    pub cursor: String,
    pub palette: Vec<String>,
}

impl Default for ColorsConfig {
    fn default() -> Self {
        Self {
            foreground: "#e6e6e6".to_string(),
            background: "#17181c".to_string(),
            cursor: "#8ab4f8".to_string(),
            palette: [
                "#1d1f21", "#cc6666", "#b5bd68", "#f0c674", "#81a2be", "#b294bb", "#8abeb7",
                "#c5c8c6", "#666666", "#d54e53", "#b9ca4a", "#e7c547", "#7aa6da", "#c397d8",
                "#70c0b1", "#eaeaea",
            ]
            .iter()
            .map(|value| value.to_string())
            .collect(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BehaviorConfig {
    /// 空 = `$SHELL`；只接受可执行文件路径，不解析参数。
    pub shell: String,
    pub keep_open_on_exit: bool,
    /// 目前未使用（VTE 没有对应属性；P1 用 selection-changed 实现）。
    pub copy_on_select: bool,
}

impl TerminalConfig {
    /// 启动 shell 的 argv；`-e` 由调用方覆盖。
    pub fn shell_argv(&self) -> Vec<String> {
        let configured = self.behavior.shell.trim();
        if !configured.is_empty() {
            return vec![configured.to_string()];
        }
        let shell = std::env::var("SHELL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "/bin/bash".to_string());
        vec![shell]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_complete() {
        let config = TerminalConfig::default();
        assert_eq!(config.font.size, 12.0);
        assert_eq!(config.colors.palette.len(), 16);
        assert_eq!(config.scrollback.lines, 10_000);
        assert!(!config.behavior.keep_open_on_exit);
        assert_eq!(config.shell_argv().len(), 1);
    }

    #[test]
    fn partial_config_keeps_defaults() {
        let config: TerminalConfig = toml::from_str(
            r##"
            [font]
            size = 15.5

            [colors]
            background = "#000000"
            "##,
        )
        .unwrap();
        assert_eq!(config.font.size, 15.5);
        assert_eq!(config.font.family, "Monospace");
        assert_eq!(config.colors.background, "#000000");
        assert_eq!(config.colors.palette.len(), 16);
    }

    #[test]
    fn configured_shell_wins() {
        let mut config = TerminalConfig::default();
        config.behavior.shell = "/bin/zsh".to_string();
        assert_eq!(config.shell_argv(), vec!["/bin/zsh"]);
    }
}
