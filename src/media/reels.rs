//! Render clips to uniform AVC/AAC segments before concatenation. Never write next to originals.
use super::{
    artwork::{ffmpeg, local, run},
    inspection,
};
use crate::{
    config,
    library::{Movie, Video, digest},
};
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

fn signature(album: &Movie) -> String {
    digest(
        &album
            .versions
            .iter()
            .map(inspection::cache_key)
            .collect::<String>(),
    )
}
fn location(dir: &Path, album: &Movie) -> PathBuf {
    dir.join(".reels").join(format!("{}.mp4", signature(album)))
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub fn create(
    dir: &Path,
    album: &Movie,
    cancel: &AtomicBool,
    progress: impl Fn(usize),
) -> Result<()> {
    ensure!(
        album.meta["album"] == true && !album.versions.is_empty(),
        "Choose a memory album."
    );
    let output = location(dir, album);
    if output.exists() {
        return Ok(());
    }
    let work = dir.join(".reels").join(config::token());
    fs::create_dir_all(&work)?;
    let _cleanup = Temporary(work.clone());
    let mut parts = String::new();
    for (i, v) in album.versions.iter().enumerate() {
        ensure!(!cancel.load(Ordering::Relaxed), "Reel cancelled.");
        let media = v
            .media
            .as_ref()
            .context("Finish FFprobe inspection before creating this reel.")?;
        progress(i + 1);
        let mut cmd = ffmpeg()?;
        local(&mut cmd, v)?;
        if media.audio.is_empty() {
            cmd.args([
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=48000:cl=stereo",
                "-map",
                "0:V:0",
                "-map",
                "1:a:0",
            ]);
        } else {
            cmd.args(["-map", "0:V:0", "-map", "0:a:0", "-af", "apad"]);
        }
        let name = format!("{i:06}.mp4");
        cmd.args(["-vf","scale=1280:720:force_original_aspect_ratio=decrease:force_divisible_by=2,pad=1280:720:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=30,format=yuv420p",
            "-c:v","libx264","-preset","veryfast","-crf","20","-threads","2","-c:a","aac","-ac","2","-ar","48000","-shortest","-map_metadata","-1","-map_chapters","-1"])
            .arg(work.join(&name));
        run(&mut cmd, 14400, cancel)?;
        parts.push_str(&format!("file '{name}'\n"));
    }
    fs::write(work.join("list.txt"), parts)?;
    let mut cmd = ffmpeg()?;
    cmd.current_dir(&work).args([
        "-protocol_whitelist",
        "file",
        "-f",
        "concat",
        "-safe",
        "1",
        "-i",
        "list.txt",
        "-c",
        "copy",
        "-movflags",
        "+faststart",
        "reel.mp4",
    ]);
    run(&mut cmd, 1800, cancel)?;
    ensure!(!cancel.load(Ordering::Relaxed), "Reel cancelled.");
    fs::rename(work.join("reel.mp4"), output)?;
    Ok(())
}
pub fn existing(dir: &Path, album: &Movie) -> Option<Movie> {
    let path = fs::canonicalize(location(dir, album)).ok()?;
    let root = fs::canonicalize(dir.join(".reels")).ok()?;
    if !path.starts_with(&root) {
        return None;
    }
    let md = path.metadata().ok()?;
    let mut m = album.clone();
    m.id = format!("{}_reel", album.id);
    let video = Video {
        name: "Memory Reel.mp4".into(),
        quality: "720p".into(),
        path,
        root,
        size: md.len(),
        id: m.id.clone(),
        ext: "mp4".into(),
        episodes: vec![],
        media: None,
        subtitles: vec![],
        edition: String::new(),
        ..m.versions.first()?.clone()
    };
    m.versions = vec![video];
    m.episode_info.clear();
    m.meta["type"] = json!("movie");
    m.meta["album"] = json!(false);
    m.meta["reel"] = json!(true);
    m.meta["name"] = json!(format!("{} / Memory Reel", m.meta["name"].as_str()?));
    m.meta["id"] = json!(m.id);
    Some(m)
}
