//! Session-specific queries and logout. Never infer a running compositor from
//! an installed executable, or fall back to another session after an IPC error.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
enum Backend {
    Yimi(PathBuf),
    Niri,
    Unsupported,
}

fn select(
    explicit: &str,
    desktop: &str,
    socket: Option<PathBuf>,
    runtime: Option<PathBuf>,
) -> Backend {
    let desktop = desktop.to_ascii_lowercase();
    match explicit.to_ascii_lowercase().as_str() {
        "smithay" | "yimi" => Backend::Yimi(
            socket
                .or_else(|| runtime.map(|p| p.join("yimi-compositor.sock")))
                .unwrap_or_default(),
        ),
        "niri" => Backend::Niri,
        "" if desktop.split(':').any(|d| d == "niri") => Backend::Niri,
        "" if socket.is_some() || desktop.split(':').any(|d| d == "yimi") => Backend::Yimi(
            socket
                .or_else(|| runtime.map(|p| p.join("yimi-compositor.sock")))
                .unwrap_or_default(),
        ),
        _ => Backend::Unsupported,
    }
}

fn backend() -> Backend {
    select(
        &std::env::var("YIMI_COMPOSITOR").unwrap_or_default(),
        &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        std::env::var_os("YIMI_COMPOSITOR_SOCKET").map(PathBuf::from),
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from),
    )
}

fn call(path: &std::path::Path, method: &str) -> Result<Value, String> {
    let mut stream = UnixStream::connect(path).map_err(|e| format!("无法连接 Yimi 会话：{e}"))?;
    let timeout = Some(Duration::from_secs(2));
    stream
        .set_read_timeout(timeout)
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(timeout)
        .map_err(|e| e.to_string())?;
    writeln!(
        stream,
        "{}",
        json!({"id": 1, "method": method, "params": null})
    )
    .map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream)
        .take(1024 * 1024)
        .read_line(&mut line)
        .map_err(|e| format!("读取 Yimi 响应失败：{e}"))?;
    let response: Value = serde_json::from_str(&line).map_err(|e| format!("Yimi 响应无效：{e}"))?;
    if response["id"].as_u64() != Some(1) {
        return Err("Yimi 响应编号不匹配".into());
    }
    if response["ok"].as_bool() != Some(true) {
        return Err(response["error"].as_str().unwrap_or("Yimi 请求失败").into());
    }
    Ok(response["data"].clone())
}

fn version(path: &std::path::Path) -> Result<String, String> {
    let data = call(path, "version")?;
    if data["version"].as_u64() != Some(1) || data["name"].as_str() != Some("yimi-compositor") {
        return Err("Yimi IPC 版本或服务名称不匹配".into());
    }
    Ok("yimi-compositor（IPC 1）".into())
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct DisplayOutput {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub transform: String,
}

fn parse_outputs(data: Value) -> Result<Vec<DisplayOutput>, String> {
    let outputs: Vec<DisplayOutput> =
        serde_json::from_value(data).map_err(|e| format!("显示器响应无效：{e}"))?;
    for output in &outputs {
        if output.name.is_empty()
            || output.width == 0
            || output.height == 0
            || !output.scale.is_finite()
            || output.scale <= 0.0
        {
            return Err("显示器尺寸或缩放无效".into());
        }
    }
    Ok(outputs)
}

fn yimi_screens(data: &Value) -> Result<String, String> {
    let outputs = parse_outputs(data.clone())?;
    Ok(if outputs.is_empty() {
        "未连接显示器".into()
    } else {
        outputs
            .iter()
            .map(|o| format!("{} · {}×{} · 缩放 {}", o.name, o.width, o.height, o.scale))
            .collect::<Vec<_>>()
            .join("；")
    })
}

pub fn displays() -> Result<Vec<DisplayOutput>, String> {
    match backend() {
        Backend::Yimi(path) => {
            version(&path)?;
            parse_outputs(call(&path, "list_outputs")?)
        }
        Backend::Niri => parse_niri_outputs(&niri(&["msg", "--json", "outputs"])?),
        Backend::Unsupported => Err("当前桌面暂不支持读取显示器信息".into()),
    }
}

fn parse_niri_outputs(raw: &str) -> Result<Vec<DisplayOutput>, String> {
    let outputs: Value = serde_json::from_str(raw).map_err(|e| format!("显示器响应无效：{e}"))?;
    let outputs = outputs.as_object().ok_or("显示器响应无效")?;
    let mut normalized = Vec::new();
    for (name, output) in outputs {
        let logical = &output["logical"];
        if logical.is_null() {
            continue;
        }
        normalized.push(json!({
            "name": name, "x": logical["x"], "y": logical["y"],
            "width": logical["width"], "height": logical["height"],
            "scale": logical["scale"], "transform": logical["transform"],
        }));
    }
    parse_outputs(Value::Array(normalized))
}

fn niri(args: &[&str]) -> Result<String, String> {
    let bin = std::env::var("YIMI_NIRI_BIN").unwrap_or_else(|_| "niri".into());
    run_command(&bin, args)
}

// Drain both pipes while the child runs, so a large outputs response cannot
// fill the pipe and deadlock the wait loop. Retain at most 1 MiB per pipe.
fn capture(
    mut pipe: impl Read + Send + 'static,
) -> std::sync::mpsc::Receiver<Result<Vec<u8>, String>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = pipe
            .by_ref()
            .take(1024 * 1024)
            .read_to_end(&mut bytes)
            .and_then(|_| std::io::copy(&mut pipe, &mut std::io::sink()))
            .map(|_| bytes)
            .map_err(|e| e.to_string());
        let _ = sender.send(result);
    });
    receiver
}

pub(super) fn run_command(bin: &str, args: &[&str]) -> Result<String, String> {
    let mut child = Command::new(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("无法执行 {bin}：{e}"))?;
    let stdout = capture(child.stdout.take().unwrap());
    let stderr = capture(child.stderr.take().unwrap());
    let start = Instant::now();
    let status;
    loop {
        match child.try_wait() {
            Ok(Some(exit)) => {
                status = exit;
                break;
            }
            Ok(None) if start.elapsed() < Duration::from_secs(5) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match result {
                    Err(e) => format!("等待 {bin} 失败：{e}"),
                    _ => format!("{bin} 请求超时"),
                });
            }
        }
    }
    let read = |receiver: std::sync::mpsc::Receiver<Result<Vec<u8>, String>>| {
        receiver
            .recv_timeout(Duration::from_secs(1))
            .map_err(|e| format!("读取命令输出失败：{e}"))?
    };
    let stdout = read(stdout)?;
    let stderr = read(stderr)?;
    if !status.success() {
        return Err(format!(
            "{bin} 请求失败（{status}）：{}",
            String::from_utf8_lossy(&stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&stdout).trim().into())
}

pub fn info() -> (String, String) {
    match backend() {
        Backend::Yimi(path) => match version(&path) {
            Ok(name) => (
                name,
                call(&path, "list_outputs")
                    .and_then(|v| yimi_screens(&v))
                    .unwrap_or_else(|e| format!("不可用：{e}")),
            ),
            Err(e) => (format!("Yimi Compositor（不可用：{e}）"), "未知".into()),
        },
        Backend::Niri => {
            let screens = niri(&["msg", "--json", "outputs"])
                .and_then(|raw| {
                    let outputs: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
                    let outputs = outputs.as_object().ok_or("显示器响应无效")?;
                    let entries: Vec<_> = outputs
                        .iter()
                        .filter_map(|(name, o)| {
                            let logical = &o["logical"];
                            Some(format!(
                                "{name} · {}×{}",
                                logical["width"].as_u64()?,
                                logical["height"].as_u64()?
                            ))
                        })
                        .collect();
                    Ok(if entries.is_empty() {
                        "未连接显示器".into()
                    } else {
                        entries.join("；")
                    })
                })
                .unwrap_or_else(|e| format!("不可用：{e}"));
            (
                niri(&["--version"]).unwrap_or_else(|e| format!("niri（不可用：{e}）")),
                screens,
            )
        }
        Backend::Unsupported => ("当前会话暂不支持".into(), "未知".into()),
    }
}

pub fn logout() -> Result<(), String> {
    match backend() {
        Backend::Yimi(path) => {
            version(&path)?;
            call(&path, "quit")?;
            Ok(())
        }
        Backend::Niri => niri(&["msg", "action", "quit", "--skip-confirmation"]).map(|_| ()),
        Backend::Unsupported => Err("当前会话暂不支持从设置注销".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    #[ignore = "requires an active Yimi session; read-only"]
    fn live_yimi_session_info() {
        assert!(matches!(backend(), Backend::Yimi(_)));
        let (name, screens) = info();
        assert_eq!(name, "yimi-compositor（IPC 1）");
        assert!(screens.contains('×'), "{screens}");
        let outputs = displays().unwrap();
        assert!(!outputs.is_empty());
        println!("{}", serde_json::to_string(&outputs).unwrap());
        assert!(!screens.contains("不可用"), "{screens}");
        println!("{name}: {screens}");
    }

    #[test]
    fn command_failure_and_large_output() {
        assert!(run_command("/bin/sh", &["-c", "echo denied >&2; exit 7"])
            .unwrap_err()
            .contains("denied"));
        let text =
            run_command("/bin/sh", &["-c", "head -c 100000 /dev/zero | tr '\\0' x"]).unwrap();
        assert_eq!(text.len(), 100000);
    }

    #[test]
    fn selects_current_session_without_probing_other_sockets() {
        let socket = Some(PathBuf::from("/nested.sock"));
        assert_eq!(select("niri", "Yimi", socket.clone(), None), Backend::Niri);
        assert_eq!(select("", "KDE:niri", socket.clone(), None), Backend::Niri);
        assert_eq!(select("", "KDE", None, None), Backend::Unsupported);
        assert_eq!(
            select("other", "Yimi", socket.clone(), None),
            Backend::Unsupported
        );
        assert_eq!(
            select("smithay", "", socket, None),
            Backend::Yimi("/nested.sock".into())
        );
        assert_eq!(
            select("", "Yimi", None, Some("/run/test".into())),
            Backend::Yimi("/run/test/yimi-compositor.sock".into())
        );
    }

    #[test]
    fn screens_include_all_outputs_and_validate_data() {
        let data = json!([{"name":"A","x":0,"y":0,"width":1920,"height":1080,"scale":1.0,"transform":"normal"},{"name":"B","x":-2560,"y":0,"width":2560,"height":1440,"scale":1.5,"transform":"90"}]);
        let text = yimi_screens(&data).unwrap();
        assert!(text.contains("A · 1920×1080"));
        assert!(text.contains("B · 2560×1440 · 缩放 1.5"));
        assert_eq!(yimi_screens(&json!([])).unwrap(), "未连接显示器");
        assert!(yimi_screens(&json!([{"name":"broken"}])).is_err());
    }

    #[test]
    fn display_parsing_preserves_coordinates_and_rejects_bad_geometry() {
        let data = json!({
            "DP-1": {"logical": {"x": -1280, "y": 20, "width":1280, "height":720, "scale":1.5, "transform":"Normal"}},
            "disabled": {"logical": null}
        });
        let outputs = parse_niri_outputs(&data.to_string()).unwrap();
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].x, -1280);
        assert_eq!(outputs[0].scale, 1.5);
        assert!(parse_niri_outputs("not json").is_err());
        for (field, invalid) in [
            ("scale", json!(0)),
            ("scale", json!(-1)),
            ("width", json!(0)),
            ("height", json!(-1)),
        ] {
            let mut bad = json!({"name":"DP-1","x":0,"y":0,"width":1920,"height":1080,"scale":1.0,"transform":"normal"});
            bad[field] = invalid;
            assert!(parse_outputs(json!([bad])).is_err());
        }
    }

    #[test]
    fn ipc_validates_reply_and_reports_rejection() {
        let path =
            std::env::temp_dir().join(format!("yimi-settings-test-{}.sock", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            for (method, reply) in [
                (
                    "version",
                    json!({"id":1,"ok":true,"data":{"name":"yimi-compositor","version":1}}),
                ),
                ("quit", json!({"id":1,"ok":false,"error":"拒绝退出"})),
                ("version", json!({"id":9,"ok":true,"data":null})),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(stream.try_clone().unwrap())
                    .read_line(&mut line)
                    .unwrap();
                assert_eq!(
                    serde_json::from_str::<Value>(&line).unwrap()["method"],
                    method
                );
                writeln!(stream, "{reply}").unwrap();
            }
        });
        assert!(version(&path).unwrap().contains("IPC 1"));
        assert_eq!(call(&path, "quit").unwrap_err(), "拒绝退出");
        assert!(version(&path).unwrap_err().contains("编号"));
        server.join().unwrap();
        std::fs::remove_file(path).unwrap();
    }
}
