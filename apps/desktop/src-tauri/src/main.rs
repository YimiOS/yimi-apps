// 防止 release 构建在 Windows 上多弹一个控制台窗口，勿删
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    yimi_desktop_lib::run()
}
