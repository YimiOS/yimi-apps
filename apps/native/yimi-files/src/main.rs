//! Yimi Files：真实文件系统文件管理器（GTK4 + GIO）。
//!
//! M0 只读浏览：目录枚举、面包屑、前进/后退/上级、隐藏文件、打开。
//! 复制/移动/回收站、搜索、缩略图、标签页按 `docs/apps/files.md` 后续补齐。

mod browser;
mod bundle;
mod entry;
mod operations;
mod theme;

use std::path::PathBuf;

use yimi_appkit::YimiApp;

fn main() -> yimi_appkit::adw::glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let initial = args
        .iter()
        .skip(1)
        .find(|arg| !arg.starts_with('-'))
        .map(PathBuf::from);
    let gtk_args = vec![args[0].clone()];

    YimiApp::new_non_unique("files", "文件")
        .version(env!("CARGO_PKG_VERSION"))
        .run_with_gtk_args(&gtk_args, move |app| {
            let browser = browser::Browser::build(app, initial.clone());
            browser.window.present();
            // 每个进程一个浏览器窗口；窗口关闭后 GApplication 退出。
            // 回调通过 Weak 引用 Browser，所以这里要让 Browser 活到进程结束。
            std::mem::forget(browser);
        })
}
