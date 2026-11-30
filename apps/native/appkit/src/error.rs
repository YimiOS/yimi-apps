//! appkit 错误类型。

use std::path::PathBuf;

/// appkit 结果。
pub type Result<T> = std::result::Result<T, Error>;

/// appkit 错误。
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("平台层错误：{0}")]
    Platform(#[from] yimi_platform::Error),

    #[error("配置 schema 版本不匹配：文件 v{found}，程序 v{expected}（{}）", .path.display())]
    SchemaMismatch {
        path: PathBuf,
        found: u32,
        expected: u32,
    },

    #[error("配置错误：{0}")]
    Config(String),

    #[error("日志初始化失败：{0}")]
    Logging(String),
}
