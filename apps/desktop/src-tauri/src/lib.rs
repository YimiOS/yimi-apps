#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        // store 的注册方式是 Builder::new().build()，与其余插件不同
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        // 本次刻意不注册 invoke_handler：还没有自定义命令
        .run(tauri::generate_context!())
        .expect("运行 Tauri 应用时出错");
}
