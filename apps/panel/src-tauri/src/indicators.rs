//! 顶栏系统状态：只读取真实系统状态，不维护假数据。
//!
//! 数据源：
//! - 音量：`wpctl`（PipeWire/WirePlumber）
//! - 网络：`nmcli`（NetworkManager）
//! - 电池：`/sys/class/power_supply`
//! - 输入法：`fcitx5-remote`
//! - 通知：`makoctl`（mako）；服务不存在时隐藏

use serde::Serialize;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct VolumeIndicator {
    pub percent: u8,
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkIndicator {
    /// `ethernet` / `wifi`
    pub kind: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatteryIndicator {
    pub percent: u8,
    /// sysfs 原始状态：Charging / Discharging / Full / ...
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InputMethodIndicator {
    /// fcitx5 内部名称，例如 pinyin / keyboard-us
    pub name: String,
    pub label: String,
    /// fcitx5 返回 2 表示激活
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotificationIndicator {
    pub count: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SystemIndicators {
    pub volume: Option<VolumeIndicator>,
    pub network: Option<NetworkIndicator>,
    pub battery: Option<BatteryIndicator>,
    pub input_method: Option<InputMethodIndicator>,
    pub notifications: Option<NotificationIndicator>,
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let result = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    String::from_utf8(result.stdout).ok()
}

fn read_trim(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_string())
}

fn parse_volume(text: &str) -> Option<VolumeIndicator> {
    let lower = text.to_ascii_lowercase();
    let value = lower.split("volume:").nth(1)?;
    let level = value.split_whitespace().next()?.parse::<f32>().ok()?;
    Some(VolumeIndicator {
        percent: (level * 100.0).round().clamp(0.0, 100.0) as u8,
        muted: lower.contains("muted"),
    })
}

fn volume() -> Option<VolumeIndicator> {
    output("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).and_then(|text| parse_volume(&text))
}

fn parse_network(text: &str) -> Option<NetworkIndicator> {
    for line in text.lines() {
        let mut fields = line.splitn(4, ':');
        let device = fields.next()?;
        let kind = fields.next()?;
        let state = fields.next()?;
        let label = fields.next().unwrap_or("");
        if device == "lo" || state != "connected" {
            continue;
        }
        let kind = match kind {
            "ethernet" | "wifi" => kind.to_string(),
            _ => continue,
        };
        return Some(NetworkIndicator {
            kind,
            label: label.replace("\\:", ":"),
        });
    }
    None
}

fn network() -> Option<NetworkIndicator> {
    output(
        "nmcli",
        &[
            "-t",
            "-f",
            "DEVICE,TYPE,STATE,CONNECTION",
            "device",
            "status",
        ],
    )
    .and_then(|text| parse_network(&text))
}

fn battery() -> Option<BatteryIndicator> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if read_trim(&path.join("type")).as_deref() != Some("Battery") {
            continue;
        }
        let capacity = read_trim(&path.join("capacity"))?.parse::<u8>().ok()?;
        let state = read_trim(&path.join("status")).unwrap_or_default();
        return Some(BatteryIndicator {
            percent: capacity.min(100),
            state,
        });
    }
    None
}

fn input_method() -> Option<InputMethodIndicator> {
    let name = output("fcitx5-remote", &["-n"])?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let active = output("fcitx5-remote", &[])
        .map(|state| state.trim() == "2")
        .unwrap_or(false);
    let label = match name.as_str() {
        "pinyin" => "拼".to_string(),
        "keyboard-us" | "keyboard" => "英".to_string(),
        _ => name
            .chars()
            .next()
            .map(|char| char.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "A".to_string()),
    };
    Some(InputMethodIndicator {
        name,
        label,
        active,
    })
}

fn parse_mako_count(text: &str) -> usize {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0;
    }
    if trimmed.starts_with('[') {
        return serde_json::from_str::<serde_json::Value>(trimmed)
            .ok()
            .and_then(|value| value.as_array().map(Vec::len))
            .unwrap_or(0);
    }
    // 当前 mako 版本的 `makoctl list` 是文本，不是 JSON。
    text.lines()
        .filter(|line| line.trim_start().starts_with("Notification "))
        .count()
}

fn notifications() -> Option<NotificationIndicator> {
    let text = output("makoctl", &["list"])?;
    Some(NotificationIndicator {
        count: parse_mako_count(&text),
    })
}

pub fn snapshot() -> SystemIndicators {
    SystemIndicators {
        volume: volume(),
        network: network(),
        battery: battery(),
        input_method: input_method(),
        notifications: notifications(),
    }
}

pub fn toggle_mute() -> Result<(), String> {
    let muted = volume()
        .map(|volume| volume.muted)
        .ok_or_else(|| "无法读取默认音频输出".to_string())?;
    // 某些 PipeWire/ALSA 组合上 `toggle` 不会改变状态，显式写 0/1 更可靠。
    let target = if muted { "0" } else { "1" };
    let status = Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", target])
        .status()
        .map_err(|err| format!("无法调用 wpctl: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("切换静音失败".to_string())
    }
}

pub fn toggle_input_method() -> Result<(), String> {
    let status = Command::new("fcitx5-remote")
        .arg("-t")
        .status()
        .map_err(|err| format!("无法调用 fcitx5-remote: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("切换输入法失败".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_volume_and_mute() {
        let volume = parse_volume("Volume: 0.42\n").expect("volume");
        assert_eq!(volume.percent, 42);
        assert!(!volume.muted);
        let muted = parse_volume("Volume: 0.07 [MUTED]\n").expect("muted volume");
        assert_eq!(muted.percent, 7);
        assert!(muted.muted);
    }

    #[test]
    fn parses_connected_network_and_skips_loopback() {
        let text =
            "lo:loopback:connected (externally):lo\nens33:ethernet:connected:Wired connection 1\n";
        let network = parse_network(text).expect("network");
        assert_eq!(network.kind, "ethernet");
        assert_eq!(network.label, "Wired connection 1");
    }

    #[test]
    fn parses_mako_notifications() {
        assert_eq!(parse_mako_count(""), 0);
        assert_eq!(parse_mako_count("[]"), 0);
        let text =
            "Notification 218: 通知测试\n  App name: Yimi\nNotification 217: Screenshot captured\n";
        assert_eq!(parse_mako_count(text), 2);
    }
}
