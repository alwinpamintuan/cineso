//! Local-only actions. The webview sends a library ID, never a program, URL or media path.
use super::{App, Msg, post, tools};
use anyhow::{Context, Result, ensure};
use cineso::{
    config,
    library::{self, Video},
    media::tool_path,
};
use serde_json::{Value, json};
use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;

fn open(target: &str) -> Result<()> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // Only a canonical indexed video or an allowlisted public trailer is passed here.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            wide("open").as_ptr(),
            wide(target).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    ensure!(
        result as isize > 32,
        "Choose a default Windows player for this file type."
    );
    Ok(())
}
fn player(which: &str) -> Option<PathBuf> {
    match which {
        "vlc" => std::env::var_os("ProgramFiles")
            .map(|root| PathBuf::from(root).join("VideoLAN/VLC/vlc.exe"))
            .filter(|p| p.is_file())
            .or_else(|| tool_path("vlc.exe")),
        "mpv" => tool_path("mpv.exe"),
        _ => None,
    }
}
fn play(v: &Video, which: &str) -> Result<()> {
    let path = v
        .path
        .canonicalize()
        .context("The file is unavailable. Check the drive or share.")?;
    ensure!(
        path == v.path
            && path.starts_with(&v.root)
            && path.is_file()
            && library::mime(&v.ext).is_some()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(&v.ext)),
        "The file has changed. Rescan first."
    );
    let name = path
        .to_string_lossy()
        .replace(r"\\?\UNC\", r"\\")
        .replace(r"\\?\", "");
    if which == "default" {
        return open(&name);
    }
    let exe =
        player(which).context("Player not found. Install it or choose the Windows default.")?;
    Command::new(exe)
        .arg("--")
        .arg(name)
        .creation_flags(0x08000000)
        .spawn()?;
    Ok(())
}
fn trailer_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn qr(text: &str) -> Result<Value> {
    let c = qrcode::QrCode::new(text.as_bytes())?;
    let w = c.width();
    let cells: Vec<_> = c
        .into_colors()
        .into_iter()
        .map(|c| u8::from(c == qrcode::Color::Dark))
        .collect();
    Ok(json!({"width":w,"cells":cells}))
}

fn network(s: &config::Settings, sharing: bool) -> Result<Value> {
    let start = Instant::now();
    let ips = config::addresses();
    let valid = ips.contains(&s.ip);
    let mut reachable = false;
    if valid && sharing {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(4))
            .user_agent("Cineso-Diagnostics")
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        reachable = client
            .get(format!("{}/manifest.json", s.base()))
            .send()
            .is_ok_and(|r| r.status().is_success());
    }
    let available =
        !sharing && valid && std::net::TcpListener::bind((s.ip.as_str(), s.port)).is_ok();
    Ok(
        json!({"ip":s.ip,"port":s.port,"ips":ips,"valid":valid,"sharing":sharing,"reachable":reachable,"available":available,"elapsed":start.elapsed().as_millis()}),
    )
}
fn diagnose(v: &Video, base: Option<String>) -> Result<Value> {
    let start = Instant::now();
    let path = v
        .path
        .canonicalize()
        .context("File unavailable. Check the drive or Windows share.")?;
    ensure!(
        path == v.path && path.starts_with(&v.root),
        "The folder changed. Rescan first."
    );
    let mut file =
        std::fs::File::open(&path).context("Windows cannot open this file for reading.")?;
    let actual = file.metadata()?.len();
    ensure!(
        actual > 0 && actual == v.size,
        "Empty or changed file. Rescan and try again."
    );
    let mut bytes = vec![0; actual.min(64 * 1024) as usize];
    file.read_exact(&mut bytes)?;
    let ms = start.elapsed().as_millis();
    // A HEAD request exercises the range route without producing a fake stream.
    let check = base.map(|b| {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(5))
            .user_agent("Cineso-Diagnostics")
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok()
            .and_then(|c| {
                c.head(format!("{b}/play/{}.{}", v.id, v.ext))
                    .header("Range", "bytes=0-0")
                    .send()
                    .ok()
            })
            .is_some_and(|r| r.status().as_u16() == 206)
    });
    Ok(json!({"elapsed":ms,"range":check,"bytes":bytes.len(),"size":actual}))
}

impl App {
    pub(super) fn cinema(&mut self, msg: &Value) -> Result<()> {
        let args = msg["value"].clone();
        let task = args["op"].as_str().unwrap_or_default().to_owned();
        let is_tool = matches!(task.as_str(), "install" | "repair" | "detect" | "test");
        if is_tool {
            ensure!(!self.tools_busy, "Media tools are busy.");
        }
        if matches!(task.as_str(), "install" | "repair") {
            ensure!(
                self.reel.is_none() && !self.progress.busy,
                "Wait for scanning and rendering to finish."
            );
        }
        if task == "network" {
            self.ips = config::addresses();
        }
        let lib = self.data.read().unwrap().clone();
        let n = self.serial;
        let proxy = self.proxy.clone();
        let s = self.s.clone();
        let sharing = self.server.is_some();
        if is_tool {
            self.tools_busy = true;
        }
        std::thread::spawn(move || {
            let work = || -> Result<Value> {
                let id = args["id"].as_str().unwrap_or_default();
                match task.as_str() {
                    "qr" => {
                        ensure!(sharing, "Start sharing first.");
                        let base = if id.is_empty() {
                            s.base()
                        } else {
                            s.private_base(id).context("Share this folder first.")?
                        };
                        qr(&format!("{base}/manifest.json"))
                    }
                    "network" => network(&s, sharing),
                    "trailer" => {
                        ensure!(
                            s.online
                                && trailer_id(id)
                                && lib.movies.iter().any(|m| m.meta["trailers"]
                                    .as_array()
                                    .is_some_and(|list| list
                                        .iter()
                                        .any(|t| t["source"] == id && t["type"] == "Trailer"))),
                            "This trailer is unavailable."
                        );
                        open(&format!("https://www.youtube.com/watch?v={id}"))?;
                        Ok(Value::Null)
                    }
                    "play" | "file" => {
                        let v = lib
                            .items()
                            .flat_map(|m| &m.versions)
                            .find(|v| v.id == id)
                            .context("Rescan the library to find this file.")?;
                        if task == "play" {
                            play(v, args["player"].as_str().unwrap_or("default"))?;
                            return Ok(Value::Null);
                        }
                        let base = if !sharing {
                            None
                        } else if s.personal(&v.source) {
                            s.private_base(&v.source)
                        } else {
                            Some(s.base())
                        };
                        diagnose(v, base)
                    }
                    _ if is_tool => tools::inspect(&task),
                    _ => anyhow::bail!("Unknown desktop command."),
                }
            };
            let data = work().unwrap_or_else(|e| json!({"error":e.to_string()}));
            post(
                &proxy,
                Msg::Cinema(
                    n,
                    is_tool,
                    json!({"op":task,"request":args["request"],"data":data}),
                ),
            );
        });
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_links_only_leave_as_modules() {
        let raw = "http://192.168.0.7:18470/01234567890123456789012345678901/manifest.json";
        let code = qr(raw).unwrap();
        let width = code["width"].as_u64().unwrap() as usize;
        assert_eq!(code["cells"].as_array().unwrap().len(), width * width);
        assert!(!code.to_string().contains("http"));
        assert!(trailer_id("123ABC_-xyz"));
        assert!(!trailer_id("123ABC/?xyz"));
    }
}
