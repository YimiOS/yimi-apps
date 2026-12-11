//! Yimi compositor IPC capture; region selection uses slurp, without GTK.
use crate::{validate_request, CaptureBackend, CaptureMode, CaptureRequest, Color, Error, Result};
use serde_json::{json, Value};
use std::{
    fs::OpenOptions,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::{FileTypeExt, OpenOptionsExt},
        net::UnixStream,
    },
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Debug, Clone)]
pub struct YimiCapture {
    socket: PathBuf,
}
impl YimiCapture {
    pub fn with_socket(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
        }
    }

    pub fn session_socket() -> Option<PathBuf> {
        let socket = std::env::var_os("YIMI_COMPOSITOR_SOCKET")
            .map(PathBuf::from)
            .or_else(|| {
                (std::env::var("YIMI_COMPOSITOR").ok().as_deref() == Some("smithay"))
                    .then(|| {
                        std::env::var_os("XDG_RUNTIME_DIR")
                            .map(|p| PathBuf::from(p).join("yimi-compositor.sock"))
                    })
                    .flatten()
            })?;
        std::fs::metadata(&socket)
            .ok()?
            .file_type()
            .is_socket()
            .then_some(socket)
    }

    fn rpc(&self, method: &str, params: Value) -> Result<Value> {
        let mut stream = UnixStream::connect(&self.socket)?;
        stream.set_read_timeout(Some(crate::DEFAULT_TIMEOUT))?;
        stream.set_write_timeout(Some(crate::DEFAULT_TIMEOUT))?;
        writeln!(
            stream,
            "{}",
            json!({"id": 1, "method": method, "params": params})
        )?;
        let mut line = String::new();
        BufReader::new(stream).take(65536).read_line(&mut line)?;
        let reply: Value = serde_json::from_str(&line).map_err(|e| Error::Parse(e.to_string()))?;
        if reply["ok"] != true {
            return Err(Error::Backend(
                reply["error"]
                    .as_str()
                    .unwrap_or("合成器未返回截图结果")
                    .to_string(),
            ));
        }
        Ok(reply["data"].clone())
    }
}

fn select_region() -> Result<[i32; 4]> {
    let mut child = Command::new("slurp")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(Error::Cancelled);
            }
            let mut text = String::new();
            if let Some(mut output) = child.stdout.take() {
                output.read_to_string(&mut text)?;
            }
            return parse_region(&text);
        }
        if started.elapsed() >= crate::REGION_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn parse_region(text: &str) -> Result<[i32; 4]> {
    let (position, size) = text
        .trim()
        .split_once(' ')
        .ok_or_else(|| Error::Parse("无法读取选择区域".into()))?;
    let (x, y) = position
        .split_once(',')
        .ok_or_else(|| Error::Parse("区域坐标无效".into()))?;
    let (w, h) = size
        .split_once('x')
        .ok_or_else(|| Error::Parse("区域尺寸无效".into()))?;
    let mut region = [0; 4];
    for (out, value) in region.iter_mut().zip([x, y, w, h]) {
        *out = value
            .parse()
            .map_err(|_| Error::Parse("区域坐标无效".into()))?;
    }
    if region[2] <= 0 || region[3] <= 0 {
        return Err(Error::Cancelled);
    }
    Ok(region)
}

impl CaptureBackend for YimiCapture {
    fn name(&self) -> &'static str {
        "Yimi Compositor"
    }
    fn supports(&self, mode: CaptureMode) -> bool {
        match mode {
            CaptureMode::Screen => true,
            CaptureMode::Region => crate::program_exists("slurp"),
            CaptureMode::Window { .. } => false,
        }
    }
    fn capture(&self, request: &CaptureRequest) -> Result<PathBuf> {
        validate_request(request)?;
        if !self.supports(request.mode) {
            return Err(Error::Unsupported(
                "当前 Yimi 后端尚不支持独立窗口截图；请使用区域或屏幕截图",
            ));
        }
        let region = if request.mode == CaptureMode::Region {
            let region = select_region()?;
            // Let the selector's separate Wayland connection unmap its overlay
            // before requesting the compositor frame.
            std::thread::sleep(Duration::from_millis(100));
            Some(region)
        } else {
            None
        };
        let output = if region.is_some() {
            let outputs = self.rpc("list_outputs", json!({}))?;
            let list = outputs
                .as_array()
                .ok_or_else(|| Error::Parse("显示器信息无效".into()))?;
            if list.len() != 1 {
                return Err(Error::Unsupported("区域截图目前仅支持单显示器"));
            }
            Some(list[0].clone())
        } else {
            None
        };
        let result = self.rpc("screenshot", json!({"show_pointer": request.show_pointer}))?;
        let source = result["path"]
            .as_str()
            .map(PathBuf::from)
            .ok_or_else(|| Error::Parse("合成器没有返回截图路径".into()))?;
        if !source.is_absolute() || source == request.path {
            return Err(Error::Parse("截图路径无效".into()));
        }
        let mut created = false;
        let capture = (|| {
            let mut target = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&request.path)?;
            created = true;
            if let (Some(region), Some(output)) = (region, output) {
                crop_png(&source, &mut target, region, &output)?;
            } else {
                let mut input = std::fs::File::open(&source)?;
                std::io::copy(&mut input, &mut target)?;
            }
            Ok(request.path.clone())
        })();
        // Only remove a compositor-owned temporary capture, never arbitrary IPC paths.
        if source.parent()
            == std::env::var_os("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .as_deref()
            && source
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("yimi-screenshot-"))
        {
            let _ = std::fs::remove_file(&source);
        }
        if capture.is_err() && created {
            let _ = std::fs::remove_file(&request.path);
        }
        capture
    }
    fn pick_color(&self) -> Result<Color> {
        Err(Error::Unsupported("Yimi 后端暂未提供取色接口"))
    }
}

fn crop_png(
    source: &std::path::Path,
    target: &mut impl Write,
    region: [i32; 4],
    output: &Value,
) -> Result<()> {
    let failure = |e: String| Error::Backend(e);
    let mut decoder = png::Decoder::new(std::fs::File::open(source)?);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| failure(e.to_string()))?;
    let mut data = vec![0; reader.output_buffer_size()];
    let frame = reader
        .next_frame(&mut data)
        .map_err(|e| failure(e.to_string()))?;
    let logical_w = output["width"]
        .as_f64()
        .filter(|w| *w > 0.)
        .ok_or_else(|| Error::Parse("显示器宽度无效".into()))?;
    let logical_h = output["height"]
        .as_f64()
        .filter(|h| *h > 0.)
        .ok_or_else(|| Error::Parse("显示器高度无效".into()))?;
    let x = ((region[0] as f64 - output["x"].as_f64().unwrap_or(0.)) * frame.width as f64
        / logical_w)
        .round() as i64;
    let y = ((region[1] as f64 - output["y"].as_f64().unwrap_or(0.)) * frame.height as f64
        / logical_h)
        .round() as i64;
    let w = (region[2] as f64 * frame.width as f64 / logical_w).round() as i64;
    let h = (region[3] as f64 * frame.height as f64 / logical_h).round() as i64;
    if x < 0
        || y < 0
        || w <= 0
        || h <= 0
        || x + w > frame.width as i64
        || y + h > frame.height as i64
    {
        return Err(Error::Parse("选择区域超出显示器范围".into()));
    }
    let channels = frame.color_type.samples();
    let mut cropped = Vec::with_capacity(w as usize * h as usize * channels);
    for row in y..y + h {
        let start = (row as usize * frame.width as usize + x as usize) * channels;
        cropped.extend_from_slice(&data[start..start + w as usize * channels]);
    }
    let mut encoder = png::Encoder::new(target, w as u32, h as u32);
    encoder.set_color(frame.color_type);
    encoder.set_depth(frame.bit_depth);
    encoder
        .write_header()
        .map_err(|e| failure(e.to_string()))?
        .write_image_data(&cropped)
        .map_err(|e| failure(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn scratch() -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("yimi-capture-test-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn ipc_screen_capture_copies_result_and_preserves_existing_target() {
        let directory = scratch();
        let source = directory.join("source.png");
        std::fs::write(&source, b"test PNG bytes").unwrap();
        let socket = directory.join("ipc.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let returned = source.clone();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(stream.try_clone().unwrap())
                .read_line(&mut line)
                .unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(request["method"], "screenshot");
            assert_eq!(request["params"]["show_pointer"], false);
            writeln!(
                stream,
                "{}",
                json!({"id":1,"ok":true,"data":{"path":returned}})
            )
            .unwrap();
        });
        let backend = YimiCapture::with_socket(socket);
        let target = directory.join("target.png");
        let request = CaptureRequest::new(CaptureMode::Screen, &target).unwrap();
        assert_eq!(backend.capture(&request).unwrap(), target);
        assert_eq!(std::fs::read(&target).unwrap(), b"test PNG bytes");
        assert!(matches!(
            backend.capture(&request),
            Err(Error::AlreadyExists(_))
        ));
        server.join().unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn ipc_error_is_reported_without_creating_destination() {
        let directory = scratch();
        let socket = directory.join("ipc.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(stream.try_clone().unwrap())
                .read_line(&mut line)
                .unwrap();
            writeln!(
                stream,
                "{}",
                json!({"id":1,"ok":false,"error":"capture unavailable"})
            )
            .unwrap();
        });
        let target = directory.join("target.png");
        let error = YimiCapture::with_socket(socket)
            .capture(&CaptureRequest::new(CaptureMode::Screen, &target).unwrap())
            .unwrap_err();
        assert!(matches!(error, Error::Backend(_)));
        assert!(!target.exists());
        server.join().unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn region_crop_accounts_for_output_origin_and_scale() {
        let directory = scratch();
        let source = directory.join("source.png");
        let mut pixels = vec![];
        for y in 0..4u8 {
            for x in 0..8u8 {
                pixels.extend_from_slice(&[x, y, 0]);
            }
        }
        let mut encoder = png::Encoder::new(std::fs::File::create(&source).unwrap(), 8, 4);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
        let mut cropped = vec![];
        crop_png(
            &source,
            &mut cropped,
            [11, 21, 2, 1],
            &json!({"x":10,"y":20,"width":4,"height":2}),
        )
        .unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(cropped))
            .read_info()
            .unwrap();
        let mut result = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut result).unwrap();
        assert_eq!((info.width, info.height), (4, 2));
        assert_eq!(&result[..3], &[2, 2, 0]);
        assert!(crop_png(
            &source,
            &mut vec![],
            [9, 20, 2, 1],
            &json!({"x":10,"y":20,"width":4,"height":2})
        )
        .is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn malformed_and_cancelled_regions_do_not_capture_screen() {
        assert_eq!(
            parse_region("-10,20 300x200\n").unwrap(),
            [-10, 20, 300, 200]
        );
        assert!(parse_region("nonsense").is_err());
        assert!(matches!(parse_region("0,0 0x10"), Err(Error::Cancelled)));
    }
}
