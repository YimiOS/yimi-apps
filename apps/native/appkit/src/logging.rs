//! 日志初始化：stderr + 状态目录里的日志文件。
//!
//! `YIMI_LOG` 优先，其次 `RUST_LOG`，默认 `info`。文件路径遵循
//! `~/.local/state/yimi/<app>/log`，超过 2 MiB 轮转为 `log.1`。
//!
//! 日志文件打不开不是致命错误：应用继续只写 stderr，并在启动时打一条警告。

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Once};

use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

static INIT: Once = Once::new();

/// 某个应用的日志路径（不保证文件已存在）。
pub fn log_path(app: &str) -> PathBuf {
    yimi_platform::XdgDirs::from_env().app_log_path(app)
}

/// 初始化全局日志；重复调用无副作用。
pub fn init(app: &str) -> PathBuf {
    let path = log_path(app);
    INIT.call_once(|| {
        let writer = match yimi_platform::open_log_file(
            &yimi_platform::XdgDirs::from_env(),
            app,
            2 * 1024 * 1024,
        ) {
            Ok(file) => DualWriter::new(Some(file)),
            Err(error) => {
                eprintln!("yimi-appkit: 无法打开日志文件 {}：{error}", path.display());
                DualWriter::new(None)
            }
        };

        let _ = tracing_subscriber::fmt()
            .with_env_filter(env_filter())
            .with_writer(writer)
            .with_ansi(false)
            .with_target(false)
            .try_init();
    });
    path
}

fn env_filter() -> EnvFilter {
    if let Ok(value) = std::env::var("YIMI_LOG") {
        if let Ok(filter) = EnvFilter::try_new(value) {
            return filter;
        }
    }
    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"))
}

#[derive(Clone)]
struct DualWriter {
    file: Option<Arc<Mutex<File>>>,
}

impl DualWriter {
    fn new(file: Option<File>) -> Self {
        Self {
            file: file.map(|file| Arc::new(Mutex::new(file))),
        }
    }
}

impl<'a> MakeWriter<'a> for DualWriter {
    type Writer = DualWriter;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

impl Write for DualWriter {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buffer);
        if let Some(file) = &self.file {
            if let Ok(mut file) = file.lock() {
                let _ = file.write_all(buffer);
                let _ = file.flush();
            }
        }
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let _ = std::io::stderr().flush();
        if let Some(file) = &self.file {
            if let Ok(mut file) = file.lock() {
                let _ = file.flush();
            }
        }
        Ok(())
    }
}
