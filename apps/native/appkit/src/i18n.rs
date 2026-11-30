//! i18n 接入点。
//!
//! MVP 阶段应用界面统一中文硬编码，gettext 还没有接进构建（没有 `po/` 与
//! `.mo` 安装流程）。这里保留 [`tr`] 与 [`init`] 两个调用点，等需要多语言时
//! 把实现换成 gettext，调用方不需要改。
//!
//! 这不是“已支持多语言”：当前 [`tr`] 原样返回输入。

use std::path::Path;

/// 初始化翻译域；当前是 no-op（gettext 未接入）。
pub fn init(_domain: &str, _locale_dir: Option<&Path>) {}

/// 翻译一段文本；当前原样返回。
pub fn tr(text: &str) -> &str {
    text
}
