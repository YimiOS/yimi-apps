//! Query and update explicitly selected local PulseAudio/PipeWire devices.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Server {
    default_sink_name: String,
    default_source_name: String,
}
#[derive(Deserialize)]
struct RawChannel {
    value: u32,
}
#[derive(Deserialize)]
struct RawDevice {
    name: String,
    description: Option<String>,
    mute: bool,
    state: String,
    volume: BTreeMap<String, RawChannel>,
    #[serde(default)]
    properties: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    channel_map: String,
    monitor_of_sink: Option<serde_json::Value>,
}
#[derive(Debug, Serialize)]
pub struct Channel {
    #[serde(skip)]
    raw: u32,
    name: String,
    percent: f64,
}
#[derive(Debug, Serialize)]
pub struct Device {
    #[serde(skip)]
    channel_map: Vec<String>,
    name: String,
    description: String,
    muted: bool,
    state: String,
    is_default: bool,
    channels: Vec<Channel>,
}
#[derive(Debug, Serialize)]
pub struct AudioInfo {
    outputs: Vec<Device>,
    inputs: Vec<Device>,
}

fn parse(raw: &str, default: &str, input: bool) -> Result<Vec<Device>, String> {
    let devices: Vec<RawDevice> =
        serde_json::from_str(raw).map_err(|e| format!("声音设备响应无效：{e}"))?;
    devices
        .into_iter()
        .filter(|d| {
            let monitor = d.name.ends_with(".monitor")
                || d.properties.get("device.class").and_then(|v| v.as_str()) == Some("monitor")
                || d.monitor_of_sink
                    .as_ref()
                    .is_some_and(|v| v.as_u64().is_some_and(|n| n != u32::MAX as u64));
            !input || !monitor
        })
        .map(|d| {
            if d.name.is_empty() {
                return Err("声音设备名称为空".into());
            }
            let description = d
                .description
                .filter(|s| !s.trim().is_empty() && s != "(null)")
                .or_else(|| {
                    d.properties
                        .get("node.nick")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| d.name.clone());
            Ok(Device {
                channel_map: d.channel_map.split(',').map(str::to_owned).collect(),
                is_default: d.name == default,
                name: d.name,
                description,
                muted: d.mute,
                state: d.state,
                channels: d
                    .volume
                    .into_iter()
                    .map(|(name, v)| Channel {
                        raw: v.value,
                        name,
                        percent: v.value as f64 / 65536.0 * 100.0,
                    })
                    .collect(),
            })
        })
        .collect()
}

pub fn read() -> Result<AudioInfo, String> {
    let query = |args: &[&str]| super::session::run_command("pactl", args);
    let server: Server = serde_json::from_str(&query(&["--format=json", "info"])?)
        .map_err(|e| format!("声音服务响应无效：{e}"))?;
    Ok(AudioInfo {
        outputs: parse(
            &query(&["--format=json", "list", "sinks"])?,
            &server.default_sink_name,
            false,
        )?,
        inputs: parse(
            &query(&["--format=json", "list", "sources"])?,
            &server.default_source_name,
            true,
        )?,
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Output,
    Input,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Volume { channel: String, percent: u32 },
    Mute { muted: bool },
    Default,
}

fn arguments(
    info: &AudioInfo,
    direction: Direction,
    name: &str,
    action: Action,
) -> Result<Vec<String>, String> {
    let (devices, kind) = match direction {
        Direction::Output => (&info.outputs, "sink"),
        Direction::Input => (&info.inputs, "source"),
    };
    // Match the current service snapshot, never aliases such as @DEFAULT_SINK@.
    let device = devices
        .iter()
        .find(|d| d.name == name)
        .ok_or("设备已断开，请刷新后重试")?;
    if name.starts_with('-') || name.contains(['\n', '\r', '\0']) {
        return Err("设备名称无效".into());
    }
    let (verb, values) = match action {
        Action::Volume { channel, percent } => {
            if percent > 100 {
                return Err("音量需在 0–100% 之间".into());
            }
            if !device.channels.iter().any(|c| c.name == channel) {
                return Err("声道已不可用，请刷新后重试".into());
            }
            if device.channel_map.len() != device.channels.len()
                || device
                    .channel_map
                    .iter()
                    .any(|name| !device.channels.iter().any(|c| &c.name == name))
            {
                return Err("设备声道顺序不可用，请刷新后重试".into());
            }
            let values = device
                .channel_map
                .iter()
                .map(|name| {
                    if name == &channel {
                        ((percent as u64 * 65536 + 50) / 100).to_string()
                    } else {
                        device
                            .channels
                            .iter()
                            .find(|c| &c.name == name)
                            .unwrap()
                            .raw
                            .to_string()
                    }
                })
                .collect();
            (format!("set-{kind}-volume"), values)
        }
        Action::Mute { muted } => (
            format!("set-{kind}-mute"),
            vec![if muted { "1" } else { "0" }.into()],
        ),
        Action::Default => (format!("set-default-{kind}"), vec![]),
    };
    let mut args = vec![verb, name.into()];
    args.extend(values);
    Ok(args)
}

pub fn change(direction: Direction, name: String, action: Action) -> Result<AudioInfo, String> {
    static UPDATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = UPDATE
        .try_lock()
        .map_err(|_| "声音操作正在进行，请稍后重试")?;
    let args = arguments(&read()?, direction.clone(), &name, action.clone())?;
    super::session::run_command(
        "pactl",
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    for _ in 0..20 {
        let state =
            read().map_err(|e| format!("声音操作已提交，但无法确认最新状态：{e}。请刷新核对。"))?;
        let devices = match direction {
            Direction::Output => &state.outputs,
            Direction::Input => &state.inputs,
        };
        let confirmed = devices
            .iter()
            .find(|d| d.name == name)
            .is_some_and(|d| match &action {
                Action::Mute { muted } => d.muted == *muted,
                Action::Default => d.is_default,
                Action::Volume { channel, percent } => d
                    .channels
                    .iter()
                    .any(|c| &c.name == channel && (c.percent - *percent as f64).abs() < 0.1),
            });
        if confirmed {
            return Ok(state);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("声音操作已提交，但服务尚未返回预期状态，请刷新核对".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn handles_monitor_sources_channels_and_missing_description() {
        let device = json!({"name":"mic","description":"(null)","mute":true,"state":"SUSPENDED","volume":{"left":{"value":32768},"right":{"value":98304}},"properties":{"node.nick":"麦克风"}});
        let mut monitor = device.clone();
        monitor["name"] = json!("output.monitor");
        let mut monitor_index = device.clone();
        monitor_index["monitor_of_sink"] = json!(42);
        let mut physical = device.clone();
        physical["monitor_of_sink"] = json!(4294967295_u64);
        let result = parse(
            &json!([monitor, monitor_index, physical]).to_string(),
            "mic",
            true,
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].description, "麦克风");
        assert!(result[0].muted && result[0].is_default);
        assert_eq!(result[0].channels[0].percent, 50.0);
        assert_eq!(result[0].channels[1].percent, 150.0);
        assert!(parse("broken", "", false).is_err());
        assert!(parse("[]", "", false).unwrap().is_empty());
    }
    #[test]
    fn write_validation_preserves_channel_order_and_untouched_volume() {
        let raw = r#"[{"name":"test","description":"test","mute":false,"state":"IDLE","channel_map":"front-right,front-left","volume":{"front-left":{"value":10000},"front-right":{"value":20000}}}]"#;
        let info = AudioInfo {
            outputs: parse(raw, "", false).unwrap(),
            inputs: vec![],
        };
        let args = arguments(
            &info,
            Direction::Output,
            "test",
            Action::Volume {
                channel: "front-left".into(),
                percent: 30,
            },
        )
        .unwrap();
        assert_eq!(args, ["set-sink-volume", "test", "20000", "19661"]);
        assert!(arguments(&info, Direction::Input, "test", Action::Default).is_err());
        assert!(arguments(&info, Direction::Output, "missing", Action::Default).is_err());
        assert!(arguments(
            &info,
            Direction::Output,
            "test",
            Action::Volume {
                channel: "front-left".into(),
                percent: 101
            }
        )
        .is_err());
        assert!(arguments(
            &info,
            Direction::Output,
            "test",
            Action::Volume {
                channel: "unknown".into(),
                percent: 20
            }
        )
        .is_err());
        assert_eq!(
            arguments(
                &info,
                Direction::Output,
                "test",
                Action::Mute { muted: true }
            )
            .unwrap(),
            ["set-sink-mute", "test", "1"]
        );
        assert_eq!(
            arguments(&info, Direction::Output, "test", Action::Default).unwrap(),
            ["set-default-sink", "test"]
        );
    }

    #[test]
    #[ignore = "creates a temporary null sink and restores it; no physical device changes"]
    fn live_virtual_device_controls() {
        let name = format!("yimi_settings_test_{}", std::process::id());
        let run = |args: &[&str]| super::super::session::run_command("pactl", args);
        let module = run(&[
            "load-module",
            "module-null-sink",
            &format!("sink_name={name}"),
        ])
        .unwrap();
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = super::super::session::run_command("pactl", &["unload-module", &self.0]);
            }
        }
        let _cleanup = Cleanup(module);
        // Some PipeWire null sinks acknowledge controls without applying them.
        // Accept only verified success, or the explicit unconfirmed-state error.
        let result = change(
            Direction::Output,
            name.clone(),
            Action::Volume {
                channel: "front-left".into(),
                percent: 27,
            },
        );
        match result {
            Ok(info) => assert!(
                (info
                    .outputs
                    .iter()
                    .find(|d| d.name == name)
                    .unwrap()
                    .channels
                    .iter()
                    .find(|c| c.name == "front-left")
                    .unwrap()
                    .percent
                    - 27.0)
                    .abs()
                    < 0.1
            ),
            Err(error) => assert!(error.contains("未返回预期状态"), "{error}"),
        }
        let result = change(
            Direction::Output,
            name.clone(),
            Action::Mute { muted: true },
        );
        match result {
            Ok(info) => assert!(info.outputs.iter().find(|d| d.name == name).unwrap().muted),
            Err(error) => assert!(error.contains("未返回预期状态"), "{error}"),
        }
        let result = change(
            Direction::Output,
            name.clone(),
            Action::Mute { muted: false },
        )
        .unwrap();
        assert!(
            !result
                .outputs
                .iter()
                .find(|d| d.name == name)
                .unwrap()
                .muted
        );
    }

    #[test]
    #[ignore = "requires local audio service; read-only"]
    fn live_audio_info() {
        let info = read().unwrap();
        println!("{}", serde_json::to_string(&info).unwrap());
    }
}
