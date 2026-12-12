//! Read-only NetworkManager snapshot. Never triggers scans or connectivity checks.
use gio::glib::{variant::ToVariant, Variant};
use serde::Serialize;
use std::collections::HashMap;
type Properties = HashMap<String, Variant>;
const SERVICE: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";

#[derive(Debug, Serialize)]
pub struct Device {
    interface: String,
    kind: u32,
    state: u32,
    connection: Option<String>,
    addresses: Vec<String>,
    gateways: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct NetworkInfo {
    state: u32,
    connectivity: u32,
    enabled: bool,
    wifi_enabled: bool,
    wifi_hardware_enabled: bool,
    devices: Vec<Device>,
    warnings: Vec<String>,
}
fn properties(
    bus: &gio::DBusConnection,
    path: &str,
    interface: &str,
) -> Result<Properties, String> {
    let reply = bus
        .call_sync(
            Some(SERVICE),
            path,
            "org.freedesktop.DBus.Properties",
            "GetAll",
            Some(&(interface,).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            3000,
            gio::Cancellable::NONE,
        )
        .map_err(|e| format!("无法读取网络服务：{e}"))?;
    reply
        .get::<(Properties,)>()
        .map(|(p,)| p)
        .ok_or_else(|| "网络服务响应格式无效".into())
}
fn number(p: &Properties, name: &str) -> Result<u32, String> {
    p.get(name)
        .and_then(|v| v.get())
        .ok_or_else(|| format!("网络响应缺少 {name}"))
}
fn boolean(p: &Properties, name: &str) -> Result<bool, String> {
    p.get(name)
        .and_then(|v| v.get())
        .ok_or_else(|| format!("网络响应缺少 {name}"))
}
fn path(p: &Properties, name: &str) -> Option<String> {
    p.get(name)
        .and_then(|v| v.str())
        .filter(|s| *s != "/")
        .map(str::to_owned)
}
fn addresses(p: &Properties) -> Result<Vec<String>, String> {
    let data = p
        .get("AddressData")
        .and_then(|v| v.get::<Vec<Properties>>())
        .ok_or("网络地址响应无效")?;
    data.iter()
        .map(|entry| {
            let address = entry
                .get("address")
                .and_then(|v| v.str())
                .ok_or("网络地址无效")?;
            let ip: std::net::IpAddr = address.parse().map_err(|_| "网络地址格式无效")?;
            let prefix = number(entry, "prefix")?;
            if prefix > if ip.is_ipv4() { 32 } else { 128 } {
                return Err("网络地址前缀无效".into());
            }
            Ok(format!("{address}/{prefix}"))
        })
        .collect()
}
fn device(p: &Properties) -> Result<Device, String> {
    Ok(Device {
        interface: p
            .get("Interface")
            .and_then(|v| v.str())
            .filter(|s| !s.is_empty())
            .ok_or("网络接口名称无效")?
            .into(),
        kind: number(p, "DeviceType")?,
        state: number(p, "State")?,
        connection: None,
        addresses: vec![],
        gateways: vec![],
    })
}
pub fn read() -> Result<NetworkInfo, String> {
    let bus = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE)
        .map_err(|e| e.to_string())?;
    let manager = properties(&bus, ROOT, SERVICE)?;
    let mut result = NetworkInfo {
        state: number(&manager, "State")?,
        connectivity: number(&manager, "Connectivity")?,
        enabled: boolean(&manager, "NetworkingEnabled")?,
        wifi_enabled: boolean(&manager, "WirelessEnabled")?,
        wifi_hardware_enabled: boolean(&manager, "WirelessHardwareEnabled")?,
        devices: vec![],
        warnings: vec![],
    };
    let paths = manager.get("Devices").ok_or("网络设备列表不可用")?;
    if paths.type_().as_str() != "ao" {
        return Err("网络设备列表格式无效".into());
    }
    for index in 0..paths.n_children() {
        let item = paths.child_value(index);
        let object = item.str().ok_or("网络设备路径无效")?;
        let p = match properties(&bus, object, &format!("{SERVICE}.Device")) {
            Ok(p) => p,
            Err(e) => {
                result.warnings.push(e);
                continue;
            }
        };
        let mut d = match device(&p) {
            Ok(d) => d,
            Err(e) => {
                result.warnings.push(e);
                continue;
            }
        };
        if d.kind == 32 {
            continue;
        } // loopback is not a user network connection
        if let Some(active) = path(&p, "ActiveConnection") {
            match properties(&bus, &active, &format!("{SERVICE}.Connection.Active")) {
                Ok(a) => d.connection = a.get("Id").and_then(|v| v.str()).map(str::to_owned),
                Err(e) => result.warnings.push(format!("{}：{e}", d.interface)),
            }
        }
        for version in [4, 6] {
            if let Some(config) = path(&p, &format!("Ip{version}Config")) {
                match properties(&bus, &config, &format!("{SERVICE}.IP{version}Config")) {
                    Ok(a) => {
                        match addresses(&a) {
                            Ok(v) => d.addresses.extend(v),
                            Err(e) => result.warnings.push(format!("{}：{e}", d.interface)),
                        }
                        if let Some(gateway) = a
                            .get("Gateway")
                            .and_then(|v| v.str())
                            .filter(|s| !s.is_empty())
                        {
                            d.gateways.push(gateway.into());
                        }
                    }
                    Err(e) => result.warnings.push(format!("{}：{e}", d.interface)),
                }
            }
        }
        result.devices.push(d);
    }
    result.devices.sort_by(|a, b| a.interface.cmp(&b.interface));
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_dual_stack_addresses_and_rejects_invalid_prefixes() {
        let entries: Vec<Properties> = vec![
            HashMap::from([
                ("address".into(), "192.0.2.1".to_variant()),
                ("prefix".into(), 24_u32.to_variant()),
            ]),
            HashMap::from([
                ("address".into(), "2001:db8::1".to_variant()),
                ("prefix".into(), 64_u32.to_variant()),
            ]),
        ];
        let mut p = HashMap::from([("AddressData".into(), entries.to_variant())]);
        assert_eq!(addresses(&p).unwrap(), ["192.0.2.1/24", "2001:db8::1/64"]);
        p.insert(
            "AddressData".into(),
            vec![HashMap::from([
                ("address".to_string(), "192.0.2.1".to_variant()),
                ("prefix".to_string(), 33_u32.to_variant()),
            ])]
            .to_variant(),
        );
        assert!(addresses(&p).is_err());
        assert!(device(&Properties::new()).is_err());
        assert!(boolean(&Properties::new(), "missing").is_err());
    }
    #[test]
    #[ignore = "reads local NetworkManager; no scans or writes"]
    fn live_network_info() {
        println!("{}", serde_json::to_string(&read().unwrap()).unwrap());
    }
}
