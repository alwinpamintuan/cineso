//! Locate and run FFprobe with local input, output limits and a timeout.
use super::metadata::{Media, parse};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub fn probe_path() -> Option<PathBuf> {
    tool_path("ffprobe.exe")
}
pub fn tool_path(tool: &str) -> Option<PathBuf> {
    let mut paths = vec![];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        paths.push(dir.join("ffprobe.exe"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let base = PathBuf::from(home).join("AppData/Local/Microsoft/WinGet");
        paths.push(base.join("Links/ffprobe.exe"));
        for prefix in ["Gyan.FFmpeg_", "yt-dlp.FFmpeg_", "BtbN.FFmpeg_"] {
            for pkg in fs::read_dir(base.join("Packages"))
                .into_iter()
                .flatten()
                .flatten()
            {
                if !pkg.file_name().to_string_lossy().starts_with(prefix) {
                    continue;
                }
                for dir in fs::read_dir(pkg.path()).into_iter().flatten().flatten() {
                    paths.push(dir.path().join("bin/ffprobe.exe"))
                }
            }
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(
            std::env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("ffprobe.exe")),
        );
    }
    paths
        .into_iter()
        .map(|p| p.with_file_name(tool))
        .find(|p| p.is_file())
}

pub(super) fn inspect(exe: &Path, file: &Path) -> Result<Media> {
    // No shell, network protocols, playlist demuxers or interactive console.
    let mut child = Command::new(exe)
        .creation_flags(0x08000000)
        .args(["-v", "error", "-protocol_whitelist", "file"])
        .args([
            "-format_whitelist",
            "matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,avi,mpegts,mpeg",
        ])
        .args([
            "-show_entries",
            concat!(
                "format=bit_rate,duration:format_tags=creation_time,com.apple.quicktime.creationdate:stream=codec_name,profile,width,height,codec_type,",
                "color_transfer,color_primaries,pix_fmt,bits_per_raw_sample,channel_layout,",
                "channels,avg_frame_rate:stream_disposition=attached_pic,default,forced:",
                "stream_tags=language,title,creation_time:stream_side_data"
            ),
        ])
        .args(["-of", "json", "-i"])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let pipe = child.stdout.take().context("No probe output")?;
    let reader = std::thread::spawn(move || {
        let mut output = Vec::new();
        pipe.take(2 * 1024 * 1024)
            .read_to_end(&mut output)
            .map(|_| output)
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(18) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Media inspection timed out")
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    let bytes = reader
        .join()
        .map_err(|_| anyhow::anyhow!("Cannot read media information"))??;
    ensure!(status.success(), "Unsupported or unreadable media");
    parse(&serde_json::from_slice(&bytes)?)
}
