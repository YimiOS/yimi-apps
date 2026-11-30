//! Yimi 终端：GTK4 + VTE4 原生终端。

mod config;
mod terminal;

use std::path::PathBuf;

use yimi_appkit::{Config, YimiApp};

use crate::config::TerminalConfig;
use crate::terminal::LaunchOptions;

const CONFIG_VERSION: u32 = 1;

fn main() {
    let options = parse_options();
    let program = std::env::args()
        .next()
        .unwrap_or_else(|| "yimi-terminal".to_string());

    YimiApp::new_non_unique("terminal", "终端")
        .version(env!("CARGO_PKG_VERSION"))
        .run_with_gtk_args(&[program], move |app| {
            let config = match Config::<TerminalConfig>::open(app.name(), CONFIG_VERSION) {
                Ok(config) => config,
                Err(error) => {
                    tracing::error!(%error, "读取终端配置失败，使用默认值");
                    Config::with_defaults(app.name(), CONFIG_VERSION)
                }
            };
            if !config.existed() {
                if let Err(error) = config.save() {
                    tracing::warn!(%error, "写入默认终端配置失败");
                }
            }
            tracing::info!(
                config = %config.path().display(),
                log = %yimi_appkit::logging::log_path(app.name()).display(),
                "启动终端"
            );

            crate::terminal::build(app, config.value().clone(), &options);
        });
}

fn parse_options() -> LaunchOptions {
    let mut options = LaunchOptions::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-e" | "--execute" => {
                options.command = args.by_ref().collect();
                break;
            }
            "--working-directory" | "-d" => {
                let Some(value) = args.next() else {
                    eprintln!("yimi-terminal: --working-directory 缺少参数");
                    continue;
                };
                let path = PathBuf::from(value);
                if path.is_dir() {
                    options.working_directory = Some(path);
                } else {
                    eprintln!("yimi-terminal: 工作目录不存在：{}", path.display());
                }
            }
            "--title" => {
                options.title = args.next();
            }
            "-h" | "--help" | "-V" | "--version" => {}
            other => {
                if other.starts_with('-') {
                    eprintln!("yimi-terminal: 忽略未知参数 {other}");
                }
            }
        }
    }
    options
}
