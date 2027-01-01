//! Profile-local stills. Both the desktop protocol and add-on accept opaque hashes only.
use crate::{
    config,
    library::{Movie, Video, digest},
    media::{inspection, tool_path},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const MAX: u64 = 8 * 1024 * 1024;
pub fn valid(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|x| x.is_ascii_hexdigit())
}
fn image(data: &[u8]) -> Result<&'static str> {
    ensure!(data.len() as u64 <= MAX, "Artwork must be under 8 MB.");
    if data.starts_with(b"\xff\xd8\xff") {
        Ok("image/jpeg")
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("image/png")
    } else {
        anyhow::bail!("Choose a JPEG or PNG image.")
    }
}
pub fn read(dir: &Path, id: &str) -> Result<(&'static str, Vec<u8>)> {
    ensure!(valid(id), "Unknown artwork");
    let file = dir.join(id);
    ensure!(fs::symlink_metadata(&file)?.is_file(), "Missing artwork");
    let mut data = vec![];
    fs::File::open(file)?.take(MAX + 1).read_to_end(&mut data)?;
    Ok((image(&data)?, data))
}
fn put(dir: &Path, id: &str, bytes: &[u8]) -> Result<String> {
    ensure!(valid(id), "Invalid image name");
    image(bytes)?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(config::token());
    fs::write(&tmp, bytes)?;
    if let Err(err) = fs::rename(&tmp, dir.join(id)) {
        let _ = fs::remove_file(tmp);
        if !dir.join(id).exists() {
            return Err(err.into());
        }
    }
    Ok(format!("art:{id}"))
}
pub fn custom(dir: &Path, data: &[u8]) -> Result<String> {
    use sha2::{Digest, Sha256};
    put(dir, &format!("{:x}", Sha256::digest(data)), data)
}
pub(super) fn ffmpeg() -> Result<Command> {
    let mut cmd = Command::new(
        tool_path("ffmpeg.exe").context("Install FFmpeg for cover frames and reels.")?,
    );
    cmd.creation_flags(0x08000000)
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-n"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::null());
    Ok(cmd)
}
pub(super) fn local(cmd: &mut Command, v: &Video) -> Result<()> {
    ensure!(
        v.path.starts_with(&v.root) && fs::canonicalize(&v.path)? == v.path,
        "The source changed. Rescan first."
    );
    cmd.args([
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        "matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,avi,mpegts,mpeg",
        "-i",
    ])
    .arg(&v.path);
    Ok(())
}
pub(super) fn run(cmd: &mut Command, seconds: u64, cancel: &AtomicBool) -> Result<()> {
    let mut child = cmd.spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(
                status.success(),
                "FFmpeg could not process this clip. Check the format and free space."
            );
            return Ok(());
        }
        if cancel.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(seconds) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Processing cancelled or timed out.")
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}
pub fn frame(dir: &Path, v: &Video, ms: u64) -> Result<String> {
    ensure!(ms <= 604800000, "Choose a frame within the video.");
    let id = digest(&format!("still:{}:{ms}", inspection::cache_key(v)));
    if dir.join(&id).is_file() {
        return Ok(format!("art:{id}"));
    }
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{}.jpg", config::token()));
    let mut cmd = ffmpeg()?;
    if ms > 0 {
        cmd.arg("-ss")
            .arg(format!("{}.{:03}", ms / 1000, ms % 1000));
    }
    local(&mut cmd, v)?;
    cmd.args([
        "-map",
        "0:V:0",
        "-frames:v",
        "1",
        "-vf",
        "scale=1120:1120:force_original_aspect_ratio=decrease:force_divisible_by=2",
        "-map_metadata",
        "-1",
        "-q:v",
        "3",
        "-update",
        "1",
    ])
    .arg(&tmp);
    let result =
        run(&mut cmd, 24, &AtomicBool::new(false)).and_then(|_| put(dir, &id, &fs::read(&tmp)?));
    let _ = fs::remove_file(tmp);
    result
}
pub fn cache(
    dir: &Path,
    m: &mut Movie,
    client: Option<&reqwest::blocking::Client>,
    generate: bool,
) -> Result<bool> {
    let mut needs = false;
    if m.meta["personal"].is_string() {
        let v = &m.versions[0];
        let ms = v
            .media
            .as_ref()
            .map_or(0, |info| (info.duration * 120.0).min(12000.) as u64);
        let id = digest(&format!("still:{}:{ms}", inspection::cache_key(v)));
        let art = if dir.join(&id).is_file() {
            format!("art:{id}")
        } else if generate {
            frame(dir, v, ms).or_else(|_| frame(dir, v, 0))?
        } else {
            return Ok(true);
        };
        m.meta["poster"] = json!(art);
        m.meta["background"] = json!(art);
    } else {
        for field in ["poster", "background", "logo"] {
            let Some(url) = m.meta[field]
                .as_str()
                .filter(|s| s.starts_with("https://image.tmdb.org/t/p/"))
            else {
                continue;
            };
            let id = digest(url);
            if !dir.join(&id).is_file() {
                if !generate || client.is_none() {
                    needs = true;
                    continue;
                }
                let mut bytes = vec![];
                client
                    .unwrap()
                    .get(url)
                    .send()?
                    .error_for_status()?
                    .take(MAX + 1)
                    .read_to_end(&mut bytes)?;
                put(dir, &id, &bytes)?;
            }
            m.meta[field] = Value::String(format!("art:{id}"));
        }
    }
    Ok(needs)
}
pub fn directory(root: &Path) -> PathBuf {
    config::profile(root).join("artwork")
}
