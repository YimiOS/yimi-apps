// Yimi Settings：普通 Tauri 窗口，不做 layer-shell。
// 只暴露真实可用的系统信息、fcitx5 状态和注销动作，避免假开关。
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use yimi_app_import::{
    check_all_updates as check_all_installed, check_update as check_installed_update,
    import_appimage, import_appimage_replace, install_trusted_key as install_key, list_installed,
    list_trusted_keys as list_keys, load_update_status as load_cached_update_status,
    remove_trusted_key as remove_key, revoke_trusted_key as revoke_trusted,
    uninstall_app as remove_installed, unrevoke_trusted_key as unrevoke_trusted,
    update_app as update_installed, InstalledApp, TrustedKey, UpdateInfo, UpdateStatus,
};
use yimi_desktop_index::{
    clear_sandbox_permissions, list_network_disabled, list_sandbox_optouts,
    list_sandbox_permissions, remove_sandbox_permission, sandbox_presets as list_sandbox_presets,
    set_network_disabled, set_sandbox_opted_out, set_sandbox_permission, SandboxPermission,
};

#[derive(Serialize)]
struct SystemInfo {
    hostname: String,
    os: String,
    kernel: String,
    session: String,
    compositor: String,
    screen: String,
    input_method: String,
    keyboard_layout: String,
}

fn niri_bin() -> String {
    std::env::var("YIMI_NIRI_BIN").unwrap_or_else(|_| "niri".to_string())
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn os_name() -> String {
    let content = fs::read_to_string("/etc/os-release").unwrap_or_default();
    for line in content.lines() {
        if let Some(value) = line.strip_prefix("PRETTY_NAME=") {
            return value.trim_matches('"').to_string();
        }
    }
    "Debian".to_string()
}

fn hostname() -> String {
    fs::read_to_string("/etc/hostname")
        .map(|value| value.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string())
}

fn kernel() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|value| value.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string())
}

fn screen() -> String {
    let bin = niri_bin();
    let Some(raw) = output(&bin, &["msg", "--json", "outputs"]) else {
        return "未知".to_string();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return "未知".to_string();
    };
    let Some(first) = value
        .as_object()
        .and_then(|outputs| outputs.values().next())
    else {
        return "未知".to_string();
    };
    let Some(logical) = first.get("logical") else {
        return "未知".to_string();
    };
    let width = logical.get("width").and_then(|value| value.as_i64());
    let height = logical.get("height").and_then(|value| value.as_i64());
    match (width, height) {
        (Some(width), Some(height)) => format!("{width}×{height}"),
        _ => "未知".to_string(),
    }
}

fn keyboard_layout() -> String {
    let Some(status) = output("localectl", &["status"]) else {
        return "未知".to_string();
    };
    for line in status.lines() {
        if let Some(value) = line.trim().strip_prefix("X11 Layout:") {
            let value = value.trim();
            if !value.is_empty() {
                return value.to_string();
            }
        }
    }
    "未知".to_string()
}

fn current_input_method() -> String {
    output("fcitx5-remote", &["-n"]).unwrap_or_else(|| "fcitx5 未运行".to_string())
}

#[tauri::command]
fn system_info() -> SystemInfo {
    let session = format!(
        "{} / {}",
        std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".to_string()),
        std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "unknown".to_string())
    );
    let compositor = output(&niri_bin(), &["--version"]).unwrap_or_else(|| "未知".to_string());

    SystemInfo {
        hostname: hostname(),
        os: os_name(),
        kernel: kernel(),
        session,
        compositor,
        screen: screen(),
        input_method: current_input_method(),
        keyboard_layout: keyboard_layout(),
    }
}

#[tauri::command]
fn set_input_method(method: String) -> Result<String, String> {
    let args: &[&str] = match method.as_str() {
        "pinyin" => &["-s", "pinyin"],
        "keyboard" => &["-s", "keyboard-us"],
        "toggle" => &["-t"],
        other => return Err(format!("未知输入法操作: {other}")),
    };

    let output = Command::new("fcitx5-remote")
        .args(args)
        .output()
        .map_err(|err| format!("无法执行 fcitx5-remote: {err}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(current_input_method())
}

#[tauri::command]
fn logout() -> Result<(), String> {
    let mut child = Command::new(niri_bin())
        .args(["msg", "action", "quit", "--skip-confirmation"])
        .spawn()
        .map_err(|err| format!("无法注销: {err}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn appimport_bin() -> String {
    let installed = Path::new("/usr/local/bin/yimi-appimport");
    if installed.is_file() {
        installed.to_string_lossy().into_owned()
    } else {
        "yimi-appimport".to_string()
    }
}

#[tauri::command]
fn installed_apps() -> Vec<InstalledApp> {
    list_installed()
}

#[tauri::command]
fn sandbox_optouts() -> Vec<String> {
    list_sandbox_optouts()
}

#[tauri::command]
fn set_app_sandbox(id: String, sandboxed: bool) -> Result<String, String> {
    let app = list_installed()
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("找不到应用: {id}"))?;
    if app.kind != "iapp" {
        return Err(format!(
            "{} 不是 AppImage 集成应用，不能修改沙箱设置",
            app.name
        ));
    }
    set_sandbox_opted_out(&id, !sandboxed)?;
    if sandboxed {
        Ok(format!("{} 已恢复沙箱启动", app.name))
    } else {
        Ok(format!(
            "{} 已允许直通；应用现在可以访问宿主 HOME，请仅对可信应用使用",
            app.name
        ))
    }
}

#[tauri::command]
fn network_disabled_apps() -> Vec<String> {
    list_network_disabled()
}

#[tauri::command]
fn set_app_network(id: String, online: bool) -> Result<String, String> {
    let app = list_installed()
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("找不到应用: {id}"))?;
    if app.kind != "iapp" {
        return Err(format!(
            "{} 不是 AppImage 集成应用，不能修改网络设置",
            app.name
        ));
    }
    set_network_disabled(&id, !online)?;
    if online {
        Ok(format!("{} 已允许联网", app.name))
    } else {
        Ok(format!(
            "{} 已禁止联网；应用只能访问沙箱内的回环网络",
            app.name
        ))
    }
}

#[tauri::command]
fn app_permissions(id: String) -> Result<Vec<SandboxPermission>, String> {
    let app = list_installed()
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("找不到应用: {id}"))?;
    if app.kind != "iapp" {
        return Err(format!(
            "{} 不是 AppImage 集成应用，不能设置文件访问",
            app.name
        ));
    }
    Ok(list_sandbox_permissions(&id))
}

#[tauri::command]
fn sandbox_permission_presets() -> Vec<String> {
    list_sandbox_presets()
}

#[tauri::command]
fn set_app_permission(id: String, path: String, read_only: bool) -> Result<(), String> {
    let app = list_installed()
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("找不到应用: {id}"))?;
    if app.kind != "iapp" {
        return Err(format!(
            "{} 不是 AppImage 集成应用，不能设置文件访问",
            app.name
        ));
    }
    set_sandbox_permission(&id, &path, read_only)
}

#[tauri::command]
fn remove_app_permission(id: String, path: String) -> Result<(), String> {
    let app = list_installed()
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("找不到应用: {id}"))?;
    if app.kind != "iapp" {
        return Err(format!(
            "{} 不是 AppImage 集成应用，不能修改文件访问",
            app.name
        ));
    }
    remove_sandbox_permission(&id, &path)
}

#[tauri::command]
fn pick_directory() -> Result<Option<String>, String> {
    let output = Command::new("zenity")
        .args([
            "--file-selection",
            "--directory",
            "--title=选择允许应用访问的目录",
        ])
        .output()
        .map_err(|err| format!("无法打开目录选择器: {err}"))?;
    if !output.status.success() {
        return Ok(None);
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok((!path.is_empty()).then_some(path))
}

fn clear_app_sandbox_policy(id: &str) {
    let _ = set_sandbox_opted_out(id, false);
    let _ = set_network_disabled(id, false);
    let _ = clear_sandbox_permissions(id);
}

#[tauri::command]
fn pick_appimage() -> Result<Option<String>, String> {
    let output = Command::new("zenity")
        .args([
            "--file-selection",
            "--title=选择 AppImage",
            "--file-filter=AppImage (*.AppImage, *.appimage) | *.AppImage *.appimage",
            "--file-filter=所有文件 | *",
        ])
        .output()
        .map_err(|err| format!("无法打开文件选择器（zenity）: {err}"))?;
    if !output.status.success() {
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if message.is_empty() {
            "文件选择器已关闭".to_string()
        } else {
            message
        });
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        Ok(None)
    } else {
        Ok(Some(path))
    }
}

#[tauri::command]
fn install_app(source: String, system: bool, replace: bool) -> Result<String, String> {
    let source_path = PathBuf::from(&source);
    if source.trim().is_empty() {
        return Err("请先选择 AppImage 文件".to_string());
    }

    if system {
        let mut command = Command::new("pkexec");
        command.arg(appimport_bin()).arg(&source).arg("--system");
        if replace {
            command.arg("--replace");
        }
        let output = command
            .output()
            .map_err(|err| format!("无法请求管理员权限: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if replace {
            if let Some(id) = stdout
                .lines()
                .find_map(|line| line.strip_prefix("已导入: "))
            {
                clear_app_sandbox_policy(id.trim());
            }
        }
        let mut message = if stdout.is_empty() {
            "系统级导入完成".to_string()
        } else {
            stdout
        };
        if replace {
            message.push_str("；已清除沙箱授权");
        }
        return Ok(message);
    }

    let app = if replace {
        import_appimage_replace(&source_path, false)?
    } else {
        import_appimage(&source_path, false)?
    };
    if replace {
        clear_app_sandbox_policy(&app.id);
    }
    Ok(if replace {
        format!(
            "已导入 {} 到 {}；已清除沙箱授权",
            app.id,
            app.path.display()
        )
    } else {
        format!("已导入 {} 到 {}", app.id, app.path.display())
    })
}

#[tauri::command]
fn check_app_update(id: String) -> Result<UpdateInfo, String> {
    let app = list_installed()
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("找不到应用: {id}"))?;
    check_installed_update(&app)
}

#[tauri::command]
fn update_app(id: String) -> Result<String, String> {
    let app = list_installed()
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("找不到应用: {id}"))?;
    if app.kind != "iapp" {
        return Err(format!("{} 不是 AppImage 集成应用，不能更新", app.name));
    }
    if app.system {
        let output = Command::new("pkexec")
            .arg(appimport_bin())
            .arg("--update")
            .arg(&id)
            .output()
            .map_err(|err| format!("无法请求管理员权限: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        clear_app_sandbox_policy(&id);
        return Ok(format!("已更新系统应用 {}；已清除沙箱授权", app.name));
    }
    let updated = update_installed(&id, false)?;
    clear_app_sandbox_policy(&id);
    let message = format!(
        "已更新 {} 到 v{}；已清除沙箱授权",
        app.name, updated.version
    );
    Ok(if let Some(key) = updated.rotated_key {
        format!("{message}，并轮换签名公钥 {key}")
    } else {
        message
    })
}

#[tauri::command]
fn update_status() -> Option<UpdateStatus> {
    load_cached_update_status()
}

#[tauri::command]
async fn check_all_app_updates() -> Result<UpdateStatus, String> {
    tauri::async_runtime::spawn_blocking(check_all_installed)
        .await
        .map_err(|err| format!("批量检查更新失败: {err}"))?
}

#[tauri::command]
fn uninstall_app(id: String) -> Result<String, String> {
    let app = list_installed()
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("找不到应用: {id}"))?;
    if app.kind != "iapp" {
        return Err(format!("{} 不是 AppImage 集成应用，不能卸载", app.name));
    }
    if app.system {
        let output = Command::new("pkexec")
            .arg(appimport_bin())
            .arg("--remove")
            .arg(&id)
            .output()
            .map_err(|err| format!("无法请求管理员权限: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        clear_app_sandbox_policy(&id);
        return Ok(format!("已卸载系统应用 {}", app.name));
    }
    remove_installed(&id)?;
    clear_app_sandbox_policy(&id);
    Ok(format!("已卸载 {id}"))
}

#[tauri::command]
fn trusted_keys() -> Vec<TrustedKey> {
    list_keys()
}

#[tauri::command]
fn pick_public_key() -> Result<Option<String>, String> {
    let mut command = Command::new("zenity");
    command
        .args(["--file-selection", "--title=选择 Ed25519 更新公钥"])
        .args([
            "--file-filter=公钥 (*.pem) | *.pem",
            "--file-filter=所有文件 | *",
        ]);
    let output = command
        .output()
        .map_err(|err| format!("无法启动文件选择器: {err}"))?;
    if !output.status.success() {
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if message.is_empty() {
            "文件选择器已关闭".to_string()
        } else {
            message
        });
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        Ok(None)
    } else {
        Ok(Some(path))
    }
}

#[tauri::command]
fn trust_key(source: String, key_id: String, system: bool) -> Result<String, String> {
    let source = source.trim();
    let key_id = key_id.trim();
    if source.is_empty() {
        return Err("请先选择 Ed25519 公钥文件".to_string());
    }
    if key_id.is_empty() {
        return Err("请填写 key_id".to_string());
    }
    if system {
        let output = Command::new("pkexec")
            .arg(appimport_bin())
            .arg("--trust-key")
            .arg(source)
            .arg("--key-id")
            .arg(key_id)
            .arg("--system")
            .output()
            .map_err(|err| format!("无法请求管理员权限: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        return Ok(format!("已安装系统级更新公钥 {key_id}"));
    }
    let path = install_key(Path::new(source), key_id, false)?;
    Ok(format!("已信任更新公钥 {key_id}（{}）", path.display()))
}

#[tauri::command]
fn untrust_key(key_id: String, system: bool) -> Result<String, String> {
    let key_id = key_id.trim();
    if key_id.is_empty() {
        return Err("缺少 key_id".to_string());
    }
    if system {
        let output = Command::new("pkexec")
            .arg(appimport_bin())
            .arg("--untrust-key")
            .arg(key_id)
            .arg("--system")
            .output()
            .map_err(|err| format!("无法请求管理员权限: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        return Ok(format!("已移除系统级更新公钥 {key_id}"));
    }
    remove_key(key_id, false)?;
    Ok(format!("已移除更新公钥 {key_id}"))
}

#[tauri::command]
fn revoke_key(key_id: String, system: bool) -> Result<String, String> {
    let key_id = key_id.trim();
    if key_id.is_empty() {
        return Err("缺少 key_id".to_string());
    }
    if system {
        let output = Command::new("pkexec")
            .arg(appimport_bin())
            .arg("--revoke-key")
            .arg(key_id)
            .arg("--system")
            .output()
            .map_err(|err| format!("无法请求管理员权限: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        return Ok(format!("已吊销系统级更新公钥 {key_id}"));
    }
    revoke_trusted(key_id, false)?;
    Ok(format!("已吊销更新公钥 {key_id}"))
}

#[tauri::command]
fn unrevoke_key(key_id: String, system: bool) -> Result<String, String> {
    let key_id = key_id.trim();
    if key_id.is_empty() {
        return Err("缺少 key_id".to_string());
    }
    if system {
        let output = Command::new("pkexec")
            .arg(appimport_bin())
            .arg("--unrevoke-key")
            .arg(key_id)
            .arg("--system")
            .output()
            .map_err(|err| format!("无法请求管理员权限: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        return Ok(format!("已解除系统级更新公钥吊销 {key_id}"));
    }
    unrevoke_trusted(key_id, false)?;
    Ok(format!("已解除更新公钥吊销 {key_id}"))
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            system_info,
            set_input_method,
            logout,
            installed_apps,
            sandbox_optouts,
            set_app_sandbox,
            network_disabled_apps,
            set_app_network,
            app_permissions,
            sandbox_permission_presets,
            set_app_permission,
            remove_app_permission,
            pick_directory,
            pick_appimage,
            install_app,
            check_app_update,
            update_app,
            update_status,
            check_all_app_updates,
            uninstall_app,
            trusted_keys,
            pick_public_key,
            trust_key,
            untrust_key,
            revoke_key,
            unrevoke_key
        ])
        .run(tauri::generate_context!())
        .expect("运行 Yimi 设置时出错");
}
