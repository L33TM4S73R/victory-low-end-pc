use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::ShaderWarmup;

pub(crate) fn run(cfg: &victory_core::Config, title: &Path, mode: ShaderWarmup) -> Result<()> {
    let title_dir = title.parent().unwrap_or(Path::new("."));
    let archive = title_dir.join("shaders.rpf");
    if !archive.is_file() {
        eprintln!("Shader warmup skipped: {} is missing", archive.display());
        return Ok(());
    }

    let exe = std::env::current_exe()?;
    let mut key = blake3::Hasher::new();
    for path in [&archive, &exe] {
        let info = path.metadata()?;
        key.update(path.as_os_str().as_encoded_bytes());
        key.update(&info.len().to_le_bytes());
        let modified = info.modified()?.duration_since(std::time::UNIX_EPOCH)?;
        key.update(&modified.as_nanos().to_le_bytes());
    }
    let mut settings: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| name.as_encoded_bytes().starts_with(b"VICTORY_"))
        .collect();
    settings.sort_unstable();
    for (name, value) in settings {
        key.update(name.as_encoded_bytes());
        key.update(b"=");
        key.update(value.as_encoded_bytes());
        key.update(b"\0");
    }
    let stamp = cfg
        .cache_subdir("shaders")?
        .join(format!(".warmed-low-end-{}", key.finalize()));
    if matches!(mode, ShaderWarmup::Auto) && stamp.is_file() {
        return Ok(());
    }

    println!("Warming shaders and compute pipelines from {}", archive.display());
    // Use a child so its host device and pipeline caches are released before the title starts.
    let status = Command::new(exe)
        .arg("shaders")
        .arg("--compute-pipelines")
        .arg(archive)
        .status()
        .context("running the offline shader compiler")?;
    ensure!(status.success(), "offline shader compiler exited with {status}");
    std::fs::write(stamp, [])?;
    Ok(())
}
