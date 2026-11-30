//! Archive 的 headless CLI：给 Files 右键和脚本用。
//!
//! M1 的创建先调用系统 `zip`/`tar`/`7z`，读取/解压仍走 `yimi-archive-core`。
//! 这比重新实现写入格式简单，也便于先验证 Files 集成；后续可换 libarchive 写入。

use std::path::PathBuf;
use std::process::Command;

use yimi_archive_core::{Archive, ExtractOptions};

pub fn run(args: &[String]) -> Option<i32> {
    let action = args.get(1)?.as_str();
    let result = match action {
        "--extract" => extract(&args[2..]),
        "--create" => create(&args[2..]),
        _ => return None,
    };
    Some(match result {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("archive: {err}");
            1
        }
    })
}

fn extract(args: &[String]) -> Result<(), String> {
    let mut archive = None;
    let mut dest = None;
    let mut overwrite = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--dest" => {
                index += 1;
                dest = args.get(index).map(PathBuf::from);
            }
            "--overwrite" => overwrite = true,
            value => archive = Some(PathBuf::from(value)),
        }
        index += 1;
    }
    let archive = archive.ok_or_else(|| "缺少归档路径".to_string())?;
    let dest = dest.ok_or_else(|| "缺少 --dest 目录".to_string())?;
    let archive = Archive::open(&archive).map_err(|err| err.to_string())?;
    let options = ExtractOptions {
        overwrite,
        ..ExtractOptions::default()
    };
    let report = archive
        .extract(&dest, &options)
        .map_err(|err| err.to_string())?;
    println!(
        "解压 {} 个条目，{} 字节，跳过 {}",
        report.entries, report.bytes, report.skipped
    );
    Ok(())
}

fn create(args: &[String]) -> Result<(), String> {
    let output = args
        .first()
        .map(PathBuf::from)
        .ok_or_else(|| "缺少输出归档路径".to_string())?;
    let output = if output.is_absolute() {
        output
    } else {
        std::env::current_dir()
            .map_err(|err| format!("无法获取当前目录：{err}"))?
            .join(output)
    };
    let sources: Vec<PathBuf> = args[1..].iter().map(PathBuf::from).collect();
    if sources.is_empty() {
        return Err("缺少要压缩的文件或目录".to_string());
    }
    if output.exists() {
        return Err(format!("目标已存在：{}", output.display()));
    }
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    }
    // 以所有源文件的共同父目录为 cwd，避免 tar/zip 把绝对路径写进归档。
    let common = common_parent(&sources);
    let relative_sources: Vec<PathBuf> = sources
        .iter()
        .map(|source| {
            source
                .strip_prefix(&common)
                .map(PathBuf::from)
                .unwrap_or_else(|_| source.clone())
        })
        .collect();
    let name = output.to_string_lossy().to_ascii_lowercase();
    let mut command = if name.ends_with(".zip") {
        let mut command = Command::new("zip");
        command.arg("-r").arg("-q").arg(&output);
        command
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let mut command = Command::new("tar");
        command.arg("-czf").arg(&output);
        command
    } else if name.ends_with(".tar.xz") || name.ends_with(".txz") {
        let mut command = Command::new("tar");
        command.arg("-cJf").arg(&output);
        command
    } else if name.ends_with(".tar") {
        let mut command = Command::new("tar");
        command.arg("-cf").arg(&output);
        command
    } else if name.ends_with(".7z") {
        let mut command = Command::new("7z");
        command.arg("a").arg("-bd").arg(&output);
        command
    } else {
        return Err("不支持的输出格式（.zip/.tar/.tar.gz/.tar.xz/.7z）".to_string());
    };
    command.current_dir(&common);
    for source in &relative_sources {
        command.arg(source);
    }
    let status = command
        .status()
        .map_err(|err| format!("无法启动压缩命令：{err}"))?;
    if !status.success() {
        return Err(format!("压缩命令失败（{status}）"));
    }
    println!("已创建 {}", output.display());
    Ok(())
}

fn common_parent(sources: &[PathBuf]) -> PathBuf {
    let mut common = sources[0]
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    for source in &sources[1..] {
        let parent = source
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        while !parent.starts_with(&common) {
            if !common.pop() {
                return PathBuf::from("/");
            }
        }
        common = parent;
    }
    common
}
