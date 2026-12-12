//! Power supply data from sysfs and profile capabilities from the local service.
use gio::glib::{variant::ToVariant, Variant};
use serde::Serialize;
use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Serialize)]
pub struct Battery {
    name: String,
    present: Option<bool>,
    percent: Option<u8>,
    status: String,
}
#[derive(Debug, Serialize)]
pub struct Supply {
    name: String,
    online: Option<bool>,
}
#[derive(Debug, Serialize)]
pub struct Profiles {
    active: String,
    available: Vec<String>,
    limited: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct PowerInfo {
    batteries: Vec<Battery>,
    supplies: Vec<Supply>,
    profiles: Option<Profiles>,
    profile_error: Option<String>,
    warnings: Vec<String>,
}

fn text(path: &Path, key: &str) -> Option<String> {
    fs::read_to_string(path.join(key))
        .ok()
        .map(|s| s.trim().into())
}
fn flag(value: Option<String>) -> Option<bool> {
    match value.as_deref() {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    }
}
fn capacity(value: Option<String>) -> Option<u8> {
    value?.parse::<u8>().ok().filter(|v| *v <= 100)
}

fn supplies(root: &Path) -> Result<(Vec<Battery>, Vec<Supply>, Vec<String>), String> {
    let entries = fs::read_dir(root).map_err(|e| format!("无法读取供电设备：{e}"))?;
    let mut batteries = Vec::new();
    let mut supplies = Vec::new();
    let mut warnings = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("读取供电设备失败：{e}"))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        match text(&path, "type").as_deref() {
            Some("Battery") if text(&path, "scope").as_deref() != Some("Device") => {
                let present = flag(text(&path, "present"));
                let percent = capacity(text(&path, "capacity"));
                if present != Some(false) && percent.is_none() {
                    warnings.push(format!("{name} 未返回有效电量"));
                }
                batteries.push(Battery {
                    name,
                    present,
                    percent,
                    status: text(&path, "status").unwrap_or_else(|| "Unknown".into()),
                });
            }
            Some("Mains" | "USB" | "USB_C" | "USB_PD" | "USB_PD_DRP" | "Wireless") => {
                let online = flag(text(&path, "online"));
                if online.is_none() {
                    warnings.push(format!("{name} 未返回供电状态"));
                }
                supplies.push(Supply { name, online });
            }
            None => warnings.push(format!("{name} 的设备类型不可用")),
            _ => {}
        }
    }
    batteries.sort_by(|a, b| a.name.cmp(&b.name));
    supplies.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((batteries, supplies, warnings))
}

const SERVICE: &str = "net.hadess.PowerProfiles";
const PATH: &str = "/net/hadess/PowerProfiles";
fn call(
    connection: &gio::DBusConnection,
    method: &str,
    params: Variant,
) -> Result<Variant, String> {
    connection
        .call_sync(
            Some(SERVICE),
            PATH,
            "org.freedesktop.DBus.Properties",
            method,
            Some(&params),
            None,
            gio::DBusCallFlags::NONE,
            3000,
            gio::Cancellable::NONE,
        )
        .map_err(|e| format!("电源模式服务不可用或拒绝操作：{e}"))
}
fn parse_profiles(properties: HashMap<String, Variant>) -> Result<Profiles, String> {
    let active = properties
        .get("ActiveProfile")
        .and_then(|v| v.get::<String>())
        .ok_or("电源模式响应缺少当前模式")?;
    let profiles = properties
        .get("Profiles")
        .and_then(|v| v.get::<Vec<HashMap<String, Variant>>>())
        .ok_or("电源模式列表无效")?;
    let mut available = Vec::new();
    for profile in profiles {
        let name = profile
            .get("Profile")
            .and_then(|v| v.get::<String>())
            .ok_or("电源模式名称无效")?;
        if !available.contains(&name) {
            available.push(name);
        }
    }
    let limited = properties
        .get("PerformanceDegraded")
        .and_then(|v| v.get::<String>())
        .filter(|s| !s.is_empty());
    Ok(Profiles {
        active,
        available,
        limited,
    })
}
fn profiles() -> Result<Profiles, String> {
    let connection = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE)
        .map_err(|e| e.to_string())?;
    let reply = call(&connection, "GetAll", (SERVICE,).to_variant())?;
    let (properties,) = reply
        .get::<(HashMap<String, Variant>,)>()
        .ok_or("电源服务响应格式无效")?;
    parse_profiles(properties)
}

pub fn read() -> Result<PowerInfo, String> {
    let (batteries, supplies, warnings) = supplies(Path::new("/sys/class/power_supply"))?;
    let (profiles, profile_error) = match profiles() {
        Ok(v) => (Some(v), None),
        Err(e) => (None, Some(e)),
    };
    Ok(PowerInfo {
        batteries,
        supplies,
        profiles,
        profile_error,
        warnings,
    })
}

fn validate_profile(current: &Profiles, profile: &str) -> Result<(), String> {
    if !["power-saver", "balanced", "performance"].contains(&profile)
        || !current.available.iter().any(|p| p == profile)
    {
        return Err("此电源模式不可用，请刷新后重试".into());
    }
    Ok(())
}

pub fn change(profile: String) -> Result<PowerInfo, String> {
    static UPDATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = UPDATE
        .try_lock()
        .map_err(|_| "电源模式操作正在进行，请稍后重试")?;
    let current = profiles()?;
    validate_profile(&current, &profile)?;
    let connection = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE)
        .map_err(|e| e.to_string())?;
    call(
        &connection,
        "Set",
        (SERVICE, "ActiveProfile", profile.to_variant()).to_variant(),
    )?;
    for _ in 0..10 {
        let state = read().map_err(|e| format!("操作已提交，无法读取最新供电状态：{e}"))?;
        if state.profiles.as_ref().is_some_and(|p| p.active == profile) {
            return Ok(state);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err("电源模式操作已提交，但未确认生效，请刷新核对".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn power_supply_fixture_handles_absence_invalid_capacity_and_peripherals() {
        let root = std::env::temp_dir().join(format!("yimi-power-{}", std::process::id()));
        for (name, values) in [
            ("AC", vec![("type", "Mains"), ("online", "1")]),
            (
                "BAT0",
                vec![
                    ("type", "Battery"),
                    ("present", "1"),
                    ("capacity", "65"),
                    ("status", "Discharging"),
                ],
            ),
            (
                "BAT1",
                vec![("type", "Battery"), ("present", "0"), ("capacity", "255")],
            ),
            (
                "mouse",
                vec![("type", "Battery"), ("scope", "Device"), ("capacity", "20")],
            ),
        ] {
            let path = root.join(name);
            fs::create_dir_all(&path).unwrap();
            for (key, value) in values {
                fs::write(path.join(key), value).unwrap();
            }
        }
        let (batteries, supplies, warnings) = supplies(&root).unwrap();
        assert_eq!(batteries.len(), 2);
        assert_eq!(batteries[0].percent, Some(65));
        assert_eq!(batteries[1].percent, None);
        assert_eq!(batteries[1].present, Some(false));
        assert_eq!(supplies[0].online, Some(true));
        assert!(warnings.is_empty());
        fs::remove_dir_all(root).unwrap();
        assert_eq!(capacity(Some("101".into())), None);
        assert_eq!(flag(Some("bad".into())), None);
    }
    #[test]
    fn profiles_keep_actual_capabilities_and_degradation() {
        let profiles = vec![HashMap::from([(
            "Profile".to_string(),
            "balanced".to_variant(),
        )])];
        let props = HashMap::from([
            ("ActiveProfile".into(), "balanced".to_variant()),
            ("Profiles".into(), profiles.to_variant()),
            (
                "PerformanceDegraded".into(),
                "high-operating-temperature".to_variant(),
            ),
        ]);
        let result = parse_profiles(props).unwrap();
        assert_eq!(result.available, ["balanced"]);
        assert!(result.limited.is_some());
        assert!(validate_profile(&result, "balanced").is_ok());
        assert!(validate_profile(&result, "performance").is_err());
        assert!(validate_profile(&result, "unknown").is_err());
        let set = (SERVICE, "ActiveProfile", "balanced".to_variant()).to_variant();
        assert_eq!(set.type_().as_str(), "(ssv)");
        assert!(parse_profiles(HashMap::new()).is_err());
    }
    #[test]
    #[ignore = "reads current power devices and profile service; no writes"]
    fn live_power_info() {
        println!("{}", serde_json::to_string(&read().unwrap()).unwrap());
    }
}
