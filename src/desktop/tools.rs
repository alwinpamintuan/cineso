//! Explicit local diagnostics and an opt-in WinGet setup. Never run an installer on startup.
use anyhow::{Context, Result, ensure};
use cineso::{config, media::tool_path};
use serde_json::{Value, json};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

fn quiet(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000);
    cmd
}
fn run(cmd: &mut Command, secs: u64) -> Result<Output> {
    let mut child = cmd.stdout(Stdio::piped()).spawn()?;
    let start = Instant::now();
    while child.try_wait()?.is_none() {
        if start.elapsed() > Duration::from_secs(secs) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Tool timed out.");
        }
        std::thread::sleep(Duration::from_millis(70));
    }
    Ok(child.wait_with_output()?)
}
fn installer() -> Option<PathBuf> {
    let path =
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft/WindowsApps/winget.exe");
    path.is_file().then_some(path)
}
fn version(tool: &str) -> Value {
    let Some(path) = tool_path(tool) else {
        return Value::Null;
    };
    let out = run(quiet(&path).arg("-version"), 6);
    let ok = out.as_ref().is_ok_and(|r| r.status.success());
    let version = out
        .ok()
        .and_then(|r| {
            String::from_utf8_lossy(&r.stdout)
                .split_whitespace()
                .nth(2)
                .map(String::from)
        })
        .unwrap_or_default();
    json!({"path":path,"version":version,"ok":ok})
}
fn test_pair() -> Result<()> {
    let ff = tool_path("ffmpeg.exe").context("FFmpeg is missing.")?;
    let probe = tool_path("ffprobe.exe").context("FFprobe is missing.")?;
    let dir = std::env::temp_dir().join(config::token());
    fs::create_dir(&dir)?;
    let clip = dir.join("test.mp4");
    let frame = dir.join("frame.jpg");
    let check = (|| -> Result<()> {
        ensure!(
            run(
                quiet(&ff)
                    .args([
                        "-v",
                        "error",
                        "-f",
                        "lavfi",
                        "-i",
                        "color=c=black:s=96x64:r=2",
                        "-t",
                        "1",
                        "-c:v",
                        "mpeg4"
                    ])
                    .arg(&clip),
                12
            )?
            .status
            .success(),
            "Creating a test clip failed."
        );
        let out = run(
            quiet(&probe)
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=width,height",
                    "-of",
                    "csv=p=0",
                ])
                .arg(&clip),
            10,
        )?;
        ensure!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("96,64"),
            "Video inspection failed."
        );
        ensure!(
            run(
                quiet(&ff)
                    .args(["-v", "error", "-i"])
                    .arg(&clip)
                    .args(["-frames:v", "1"])
                    .arg(&frame),
                10
            )?
            .status
            .success()
                && frame.metadata()?.len() > 0,
            "Thumbnail generation failed."
        );
        Ok(())
    })();
    let _ = fs::remove_file(clip);
    let _ = fs::remove_file(frame);
    let _ = fs::remove_dir(dir);
    check
}
pub(super) fn inspect(op: &str) -> Result<Value> {
    if matches!(op, "install" | "repair") {
        let exe = installer()
            .context("Install App Installer from Microsoft or place both tools beside Cineso.")?;
        let mut cmd = quiet(&exe);
        cmd.args([
            "install",
            "--exact",
            "--id",
            "Gyan.FFmpeg",
            "--source",
            "winget",
            "--scope",
            "user",
            "--disable-interactivity",
            "--accept-source-agreements",
            "--accept-package-agreements",
        ]);
        if op == "repair" {
            cmd.arg("--force");
        }
        // Let Windows Package Manager verify the archive against its own manifest.
        ensure!(
            cmd.stdout(Stdio::null()).status()?.success(),
            "WinGet could not finish. Check App Installer and the connection or choose Repair."
        );
    }
    let test = if op == "detect" {
        Value::Null
    } else {
        match test_pair() {
            Ok(()) => json!({"ok":true}),
            Err(e) => json!({"error":e.to_string()}),
        }
    };
    Ok(
        json!({"ffmpeg":version("ffmpeg.exe"),"ffprobe":version("ffprobe.exe"),"test":test,"installer":installer().is_some()}),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "Requires a local FFmpeg pair"]
    fn synthetic_tool_check() {
        super::test_pair().unwrap();
    }
}
