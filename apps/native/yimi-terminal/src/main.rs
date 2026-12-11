//! Yimi 终端：GTK4 + VTE4 原生终端。

mod config;
mod terminal;
mod window;

use std::path::PathBuf;

use yimi_appkit::{Config, YimiApp};

use crate::config::TerminalConfig;
use crate::terminal::LaunchOptions;

const CONFIG_VERSION: u32 = 1;

fn main() {
    let program = std::env::args()
        .next()
        .unwrap_or_else(|| "yimi-terminal".to_string());
    let options = parse_args(std::env::args().skip(1));
    if options.help {
        print_help(&program);
        return;
    }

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

/// 解析终端自有参数。`-e` 之后的全部参数都归子进程，不再解析。
fn parse_args(args: impl IntoIterator<Item = String>) -> LaunchOptions {
    let mut options = LaunchOptions::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-e" | "--execute" => {
                options.command = args.collect();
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
            "-h" | "--help" => {
                options.help = true;
            }
            "-V" | "--version" => {}
            other => {
                if other.starts_with('-') {
                    eprintln!("yimi-terminal: 忽略未知参数 {other}");
                }
            }
        }
    }
    options
}

fn print_help(program: &str) {
    println!(
        "{program} — 基于 VTE4 的原生终端\n\
         \n\
         用法: {program} [选项] [--] [命令...]\n\
         \n\
         选项:\n\
         \x20 -e, --execute CMD...       启动时执行命令，其余参数全部交给它\n\
         \x20 -d, --working-directory DIR 指定初始工作目录（默认 $HOME）\n\
         \x20     --title TITLE          设置窗口标题\n\
         \x20 -h, --help                 显示本帮助\n\
         \x20 -V, --version              显示版本"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(list: &[&str]) -> LaunchOptions {
        parse_args(list.iter().map(|value| value.to_string()))
    }

    #[test]
    fn execute_takes_rest_of_args() {
        let options = parse(&["-e", "sh", "-c", "stty size"]);
        assert_eq!(options.command, vec!["sh", "-c", "stty size"]);
    }

    #[test]
    fn working_directory_must_exist() {
        let dir = std::env::temp_dir();
        let options = parse(&["-d", dir.to_str().unwrap()]);
        assert_eq!(options.working_directory, Some(dir));

        let missing = parse(&["--working-directory", "/definitely/not/here"]);
        assert_eq!(missing.working_directory, None);
    }

    #[test]
    fn title_and_help_are_parsed() {
        let options = parse(&["--title", "构建", "--help"]);
        assert_eq!(options.title.as_deref(), Some("构建"));
        assert!(options.help);
    }

    #[test]
    fn unknown_flags_are_ignored() {
        let options = parse(&["--nope", "value"]);
        assert!(options.command.is_empty());
        assert!(!options.help);
    }
}
