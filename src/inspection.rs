use crate::library::{Movie, Video, digest, rank};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct Track {
    pub codec: String,
    pub language: String,
    pub layout: String,
    pub label: String,
    pub default: bool,
    pub forced: bool,
}
#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct Media {
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub profile: String,
    pub bits: u32,
    pub range: String,
    pub fps: f64,
    pub mbps: f64,
    pub duration: f64,
    pub audio: Vec<Track>,
    pub embedded: Vec<Track>,
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn probe_path() -> Option<PathBuf> {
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
    paths.into_iter().find(|p| p.is_file())
}
fn inspect(exe: &Path, file: &Path) -> Result<Media> {
    // No shell, network protocols, playlist demuxers or interactive console.
    let mut child=Command::new(exe).creation_flags(0x08000000)
      .args(["-v","error","-protocol_whitelist","file","-format_whitelist","matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,avi,mpegts,mpeg","-show_entries",
      "format=bit_rate,duration:stream=codec_name,profile,width,height,codec_type,color_transfer,color_primaries,pix_fmt,bits_per_raw_sample,channel_layout,channels,avg_frame_rate:stream_disposition=attached_pic,default,forced:stream_tags=language,title:stream_side_data",
      "-of","json","-i"]).arg(file)
      .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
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
fn number(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str()?.parse::<f64>().ok())
        .filter(|f| f.is_finite() && *f > 0.)
        .unwrap_or_default()
}
fn string(v: &Value) -> String {
    v.as_str()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect()
}
fn codec(v: &Value) -> String {
    let name = string(&v["codec_name"]);
    match name.as_str() {
        "h264" => "H.264".into(),
        "hevc" => "HEVC".into(),
        "eac3" => "E-AC-3".into(),
        "ac3" => "AC-3".into(),
        "truehd" => "TrueHD".into(),
        "subrip" => "SRT".into(),
        "hdmv_pgs_subtitle" => "PGS".into(),
        "dvd_subtitle" => "VobSub".into(),
        "dts" if string(&v["profile"]).starts_with("DTS-") => string(&v["profile"]),
        _ => name.to_uppercase(),
    }
}
fn track(v: &Value) -> Track {
    let mut layout = string(&v["channel_layout"])
        .split('(')
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned();
    if layout.is_empty()
        && let Some(n) = v["channels"].as_u64()
    {
        layout = format!("{n} ch")
    }
    let mut codec = codec(v);
    if string(&v["profile"]).to_lowercase().contains("atmos") {
        codec.push_str(" Atmos")
    }
    Track {
        codec,
        layout,
        language: string(&v["tags"]["language"]).to_uppercase(),
        label: string(&v["tags"]["title"]),
        default: v["disposition"]["default"] == 1,
        forced: v["disposition"]["forced"] == 1,
    }
}
pub(crate) fn parse(data: &Value) -> Result<Media> {
    let tracks = data["streams"].as_array().context("No tracks")?;
    let v = tracks
        .iter()
        .filter(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1)
        .max_by_key(|s| {
            (
                s["disposition"]["default"] == 1,
                s["width"].as_u64().unwrap_or_default(),
            )
        })
        .context("No video")?;
    let w = number(&v["width"]) as u32;
    let h = number(&v["height"]) as u32;
    ensure!(w > 0 && h > 0, "No dimensions");
    let side = v["side_data_list"].to_string().to_lowercase();
    let transfer = string(&v["color_transfer"]);
    let range = if side.contains("dovi") || side.contains("dolby vision") {
        "Dolby Vision"
    } else if side.contains("hdr10+") || side.contains("2094-40") {
        "HDR10+"
    } else if transfer == "arib-std-b67" {
        "HLG"
    } else if transfer == "smpte2084" {
        "HDR (PQ)"
    } else if matches!(
        transfer.as_str(),
        "bt709" | "smpte170m" | "bt470bg" | "iec61966-2-1" | "bt2020-10" | "bt2020-12"
    ) {
        "SDR"
    } else {
        ""
    };
    let pixel = string(&v["pix_fmt"]);
    let mut bits = number(&v["bits_per_raw_sample"]) as u32;
    if bits == 0 {
        bits = [10, 12, 14, 16, 9]
            .into_iter()
            .find(|n| pixel.contains(&format!("p{n}")) || pixel.contains(&format!("p0{n}")))
            .unwrap_or(if pixel.starts_with("yuv") || pixel == "nv12" {
                8
            } else {
                0
            });
    }
    let fps = string(&v["avg_frame_rate"])
        .split_once('/')
        .and_then(|(n, d)| {
            let d = d.parse::<f64>().ok()?;
            let n = n.parse::<f64>().ok()?;
            (d > 0. && n > 0. && n.is_finite()).then_some(n / d)
        })
        .unwrap_or_default();
    let select = |kind: &str| {
        tracks
            .iter()
            .filter(|s| s["codec_type"] == kind)
            .map(track)
            .collect()
    };
    Ok(Media {
        width: w,
        height: h,
        codec: codec(v),
        profile: string(&v["profile"]),
        bits,
        range: range.into(),
        fps,
        mbps: number(&data["format"]["bit_rate"]) / 1e6,
        duration: number(&data["format"]["duration"]),
        audio: select("audio"),
        embedded: select("subtitle"),
    })
}
impl Media {
    pub fn quality(&self) -> String {
        let w = self.width;
        let h = self.height;
        if w >= 7000 || h >= 4000 {
            "8K".into()
        } else if w >= 3600 || h >= 2100 {
            "2160p".into()
        } else if w >= 1800 || h >= 1060 {
            "1080p".into()
        } else if w >= 1250 || h >= 700 {
            "720p".into()
        } else {
            format!("{h}p")
        }
    }
    pub fn hdr(&self) -> bool {
        !self.range.is_empty() && self.range != "SDR"
    }
    pub fn summary(&self) -> String {
        let mut parts = vec![
            format!("{}×{}", self.width, self.height),
            self.codec.clone(),
        ];
        if self.bits > 0 {
            parts.push(format!("{}-bit", self.bits))
        }
        if self.fps > 0. {
            parts.push(format!(
                "{} fps",
                format!("{:.3}", self.fps)
                    .trim_end_matches('0')
                    .trim_end_matches('.')
            ))
        }
        if self.mbps > 0. {
            parts.push(format!("{:.1} Mbps", self.mbps))
        }
        parts.retain(|s| !s.is_empty());
        let mut lines = vec![parts.join("  /  ")];
        let mut tracks = self.audio.iter().collect::<Vec<_>>();
        tracks.sort_by_key(|t| !t.default);
        let mut audio = tracks
            .iter()
            .take(2)
            .map(|a| {
                [a.codec.as_str(), a.layout.as_str(), a.language.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("  /  ");
        if tracks.len() > 2 {
            audio.push_str(&format!(" +{} more", tracks.len() - 2));
        }
        if !audio.is_empty() {
            lines.push(audio)
        }
        lines.join("\n")
    }
}

pub fn cache_key(v: &Video) -> String {
    digest(&format!(
        "info-v1\0{}\0{}\0{}",
        v.path.display(),
        v.size,
        v.stamp
    ))
}
pub fn init(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS probes(key TEXT PRIMARY KEY,result TEXT,checked INTEGER);
        CREATE TABLE IF NOT EXISTS additions(path TEXT PRIMARY KEY,seen INTEGER);",
    )?;
    Ok(())
}
pub fn restore(db: &Connection, v: &mut Video) -> Result<bool> {
    let path = digest(&v.path.to_string_lossy());
    db.execute(
        "INSERT OR IGNORE INTO additions VALUES(?1,?2)",
        params![path, now()],
    )?;
    v.added = db.query_row("SELECT seen FROM additions WHERE path=?1", [path], |row| {
        row.get(0)
    })?;
    let cached: Option<(String, u64)> = db
        .query_row(
            "SELECT result,checked FROM probes WHERE key=?1",
            [cache_key(v)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((raw, checked)) = cached {
        if let Ok(media) = serde_json::from_str::<Media>(&raw) {
            v.quality = media.quality();
            v.media = Some(media);
            return Ok(false);
        }
        if now().saturating_sub(checked) < 600 {
            v.failed = true;
            return Ok(false);
        }
    }
    Ok(true)
}
pub fn update(db: &Connection, exe: &Path, v: &mut Video) -> Result<()> {
    if fs::canonicalize(&v.path).ok().as_deref() != Some(v.path.as_path()) {
        return Ok(());
    }
    let result = inspect(exe, &v.path).ok();
    db.execute(
        "INSERT OR REPLACE INTO probes VALUES(?1,?2,?3)",
        params![cache_key(v), serde_json::to_string(&result)?, now()],
    )?;
    if let Some(media) = result {
        v.quality = media.quality();
        v.media = Some(media)
    } else {
        v.failed = true
    }
    Ok(())
}
pub fn sort(m: &mut Movie) {
    m.versions.sort_by_key(|v| (-rank(v), v.name.clone()))
}
