//! Checks and staging are independent of the streaming runtime. Only a cold
//! launch, or a user restart with sharing OFF, may hand off to the installer.
use crate::config;
use anyhow::{Context, Result, bail, ensure};
use reqwest::{StatusCode, blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

pub const DEFAULT_REPO: &str = "alwinpamintuan/cineso";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const PUBLIC_KEY: &str = include_str!("../update-public.hex");
const MAX: u64 = 100 * 1024 * 1024;
const META_MAX: u64 = 4096;
const APP: &str = "Cineso.exe";
const INDEX: &str = "Cineso.update.json";
const BACKUP: &str = "Cineso.previous.exe";
const HELPER: &str = "--finish-cineso-update";
const SKIP: &str = "--skip-update-once";

pub fn repository(input: &str) -> Result<String> {
    let s = input.trim().trim_end_matches('/');
    let s = s.strip_prefix("https://github.com/").unwrap_or(s);
    let s = s.strip_suffix(".git").unwrap_or(s);
    let (owner, repo) = s
        .split_once('/')
        .context("Enter a GitHub repository as owner/repo.")?;
    ensure!(
        !owner.is_empty()
            && owner.len() <= 39
            && owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !repo.is_empty()
            && repo.len() <= 100
            && !matches!(repo, "." | "..")
            && repo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')),
        "Enter a GitHub repository as owner/repo."
    );
    Ok(s.to_ascii_lowercase())
}
fn version(s: &str) -> Result<[u32; 3]> {
    let mut parts = s.split('.');
    let mut out = [0u32; 3];
    for slot in &mut out {
        let p = parts.next().context("Expected a stable release version.")?;
        ensure!(
            !(p.len() > 1 && p.starts_with('0')) && p.bytes().all(|b| b.is_ascii_digit()),
            "Expected a stable release version."
        );
        *slot = p.parse().context("Expected a stable release version.")?;
    }
    ensure!(parts.next().is_none(), "Expected a stable release version.");
    Ok(out)
}
fn decode<const N: usize>(text: &str) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    ensure!(
        text.len() == 2 * N && text.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid signing data."
    );
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[2 * i..2 * i + 2], 16)?;
    }
    Ok(bytes)
}
fn verify_signature(public: &str, message: &[u8], signature: &str) -> Result<()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Security::Cryptography::*;
    let blob = decode::<72>(public.trim())?;
    let sig = decode::<64>(signature)?;
    let hash = Sha256::digest(message);
    let mut alg = null_mut();
    let mut key = null_mut();
    // CNG uses BCRYPT_ECCPUBLIC_BLOB keys and fixed-width P1363 signatures.
    // The buffers stay live for each synchronous call. Release both handles.
    unsafe {
        ensure!(
            BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_ECDSA_P256_ALGORITHM, null(), 0) == 0,
            "Cannot open Windows signature verification."
        );
        let imported = BCryptImportKeyPair(
            alg,
            null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut key,
            blob.as_ptr(),
            blob.len() as u32,
            0,
        ) == 0;
        let ok = imported
            && BCryptVerifySignature(key, null(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0) == 0;
        if imported {
            BCryptDestroyKey(key);
        }
        BCryptCloseAlgorithmProvider(alg, 0);
        ensure!(
            ok,
            "Update signature rejected. The installed app is unchanged."
        );
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: String,
    size: u64,
    sha256: String,
    signature: String,
}
// Check the PE header before asking Windows to launch an update. Old DOS
// images also start with MZ and can cause a modal compatibility prompt.
fn x64_image(data: &[u8]) -> bool {
    if data.len() < 64 || !data.starts_with(b"MZ") {
        return false;
    }
    let offset = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
    let Some(header) = data.get(offset..) else {
        return false;
    };
    header.starts_with(b"PE\0\0\x64\x86") && header.get(24..26) == Some(&[0x0b, 0x02])
}
impl Manifest {
    fn verify(&self, tag: &str, public: &str) -> Result<()> {
        ensure!(
            self.version == tag && version(tag)? > version(CURRENT)?,
            "Release and update versions do not match."
        );
        ensure!((1..=MAX).contains(&self.size), "Invalid update size.");
        decode::<32>(&self.sha256)?;
        let message = format!(
            "Cineso Windows x64\n{}\n{}\n{}\n",
            self.version, self.size, self.sha256
        );
        verify_signature(public, message.as_bytes(), &self.signature)
    }
    fn check_file(&self, data: &[u8]) -> Result<()> {
        ensure!(
            data.len() as u64 == self.size
                && x64_image(data)
                && format!("{:x}", Sha256::digest(data)) == self.sha256,
            "Update file is incomplete or changed. Nothing was installed."
        );
        Ok(())
    }
}
#[derive(Deserialize)]
struct Asset {
    id: u64,
    name: String,
    size: u64,
    state: String,
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
impl Release {
    fn newer(&self) -> Result<Option<&str>> {
        if self.draft || self.prerelease {
            return Ok(None);
        }
        let tag = self.tag_name.strip_prefix('v').unwrap_or(&self.tag_name);
        Ok((version(tag)? > version(CURRENT)?).then_some(tag))
    }
    fn asset(&self, name: &str, limit: u64) -> Result<&Asset> {
        let mut assets = self
            .assets
            .iter()
            .filter(|a| a.name == name && a.state == "uploaded");
        let a = assets
            .next()
            .with_context(|| format!("Release is missing {name}."))?;
        ensure!(
            assets.next().is_none() && (1..=limit).contains(&a.size),
            "Unexpected release assets."
        );
        Ok(a)
    }
}
fn endpoint_allowed(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|h| {
            h == "api.github.com" || h == "github.com" || h.ends_with(".githubusercontent.com")
        })
}
fn download(client: &Client, url: String, json: bool, max: u64) -> Result<Option<Vec<u8>>> {
    let response = client
        .get(url)
        .header(
            "Accept",
            if json {
                "application/vnd.github+json"
            } else {
                "application/octet-stream"
            },
        )
        .send()
        .context("Cannot reach GitHub. Check your connection and try again.")?;
    match response.status() {
        StatusCode::NOT_FOUND if json => return Ok(None),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            bail!("GitHub limited this request. Try again later.")
        }
        StatusCode::OK => {}
        _ => bail!("GitHub could not deliver the release. Try again later."),
    }
    ensure!(
        response.content_length().is_none_or(|n| n <= max),
        "Update exceeds the download limit."
    );
    let mut body = Vec::new();
    response
        .take(max + 1)
        .read_to_end(&mut body)
        .context("The download was interrupted.")?;
    ensure!(
        body.len() as u64 <= max,
        "Update exceeds the download limit."
    );
    Ok(Some(body))
}
fn cache_path(dir: &Path, repo: &str) -> PathBuf {
    dir.join(format!(
        "release-{:x}.pending",
        Sha256::digest(repo.as_bytes())
    ))
}
fn atomic_write(path: &Path, parts: &[&[u8]]) -> Result<()> {
    let temp = path.with_extension(format!("{}.tmp", config::token()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| -> Result<()> {
        for bytes in parts {
            file.write_all(bytes)?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
fn stage(dir: &Path, repo: &str, manifest: &Manifest, bytes: &[u8], manual: bool) -> Result<()> {
    manifest.check_file(bytes)?;
    let line = serde_json::to_vec(&(manual, manifest))?;
    atomic_write(&cache_path(dir, repo), &[&line, b"\n", bytes])
        .context("Could not save the update. Check free disk space.")
}
fn pending(dir: &Path, repo: &str, auto: bool) -> Result<Option<(String, Vec<u8>)>> {
    pending_with_key(dir, repo, auto, PUBLIC_KEY)
}
fn pending_with_key(
    dir: &Path,
    repo: &str,
    auto: bool,
    key: &str,
) -> Result<Option<(String, Vec<u8>)>> {
    let path = cache_path(dir, repo);
    let f = match File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut buf = Vec::new();
    f.take(MAX + META_MAX + 2).read_to_end(&mut buf)?;
    let n = buf
        .iter()
        .take(META_MAX as usize)
        .position(|&x| x == b'\n')
        .context("Invalid update package.")?;
    let (manual, m): (bool, Manifest) =
        serde_json::from_slice(&buf[..n]).context("Cannot read the pending update.")?;
    if version(&m.version)? <= version(CURRENT)? {
        let _ = fs::remove_file(path);
        return Ok(None);
    }
    if !manual && !auto {
        return Ok(None);
    }
    m.verify(&m.version, key)?;
    let bytes = buf.split_off(n + 1);
    m.check_file(&bytes)?;
    Ok(Some((m.version, bytes)))
}
#[derive(Default, Clone, Serialize)]
pub struct Status {
    pub busy: bool,
    pub ready: Option<String>,
    pub message: String,
    pub failed: bool,
}
impl Status {
    pub fn error(e: anyhow::Error) -> Self {
        Self {
            failed: true,
            message: e.to_string(),
            ..Default::default()
        }
    }
    fn note(s: &str) -> Self {
        Self {
            message: s.into(),
            ..Default::default()
        }
    }
}
fn fetch_release(
    release: &Release,
    dir: &Path,
    repo: &str,
    manual: bool,
    public: &str,
    mut load: impl FnMut(&Asset) -> Result<Vec<u8>>,
    progress: impl Fn(&str),
) -> Result<Status> {
    let Some(tag) = release.newer()? else {
        return Ok(Status::note("You’re up to date."));
    };
    let index = release.asset(INDEX, META_MAX)?;
    let m: Manifest =
        serde_json::from_slice(&load(index)?).context("Unreadable update manifest.")?;
    m.verify(tag, public)?;
    let binary = release.asset(APP, MAX)?;
    ensure!(
        binary.size == m.size,
        "Release size does not match its signature."
    );
    progress(&format!("Downloading version {tag}…"));
    let bytes = load(binary)?;
    progress("Verifying the download…");
    stage(dir, repo, &m, &bytes, manual)?;
    Ok(Status {
        ready: Some(tag.to_string()),
        message: format!("Version {tag} is ready for the next launch."),
        ..Default::default()
    })
}
pub fn check(dir: &Path, repo: &str, manual: bool, progress: impl Fn(&str)) -> Result<Status> {
    let repo = repository(repo)?;
    let client = Client::builder()
        .https_only(true)
        .user_agent(concat!("Cineso/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(100))
        .redirect(Policy::custom(|a| {
            if a.previous().len() < 6 && endpoint_allowed(a.url()) {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()?;
    let base = format!("https://api.github.com/repos/{repo}/releases");
    let Some(info) = download(&client, format!("{base}/latest"), true, 2 * 1024 * 1024)? else {
        return Ok(Status::note(
            "No public release found. Check the repository or try later.",
        ));
    };
    let release: Release =
        serde_json::from_slice(&info).context("GitHub returned invalid release data.")?;
    fetch_release(
        &release,
        dir,
        &repo,
        manual,
        PUBLIC_KEY,
        |a| {
            let bytes = download(&client, format!("{base}/assets/{}", a.id), false, a.size)?
                .context("Missing release file.")?;
            ensure!(bytes.len() as u64 == a.size, "Incomplete release file.");
            Ok(bytes)
        },
        progress,
    )
}

pub fn can_restart(sharing: bool, auto_starting: bool, status: &Status) -> bool {
    !sharing && !auto_starting && !status.busy && status.ready.is_some()
}
fn read_executable(path: &Path) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    File::open(path)?.take(MAX + 1).read_to_end(&mut buf)?;
    ensure!(
        buf.len() as u64 <= MAX && buf.starts_with(b"MZ"),
        "Invalid Cineso executable."
    );
    Ok(buf)
}
fn same_name(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case(name))
}
fn locked_copy(path: &Path, data: &[u8]) -> Result<File> {
    atomic_write(path, &[data])?;
    // Keep the verified file open without write/delete sharing through CreateProcess.
    let mut file = OpenOptions::new().read(true).share_mode(1).open(path)?;
    let mut buf = Vec::new();
    std::io::Read::by_ref(&mut file)
        .take(MAX + 1)
        .read_to_end(&mut buf)?;
    ensure!(buf == data, "Installed file changed before launch.");
    Ok(file)
}
/// This must run before starting the server, or at explicit restart with sharing off.
pub fn handoff(root: &Path, s: &config::Settings, startup: bool) -> Result<bool> {
    let dir = config::profile(root);
    if pending(&dir, &s.update_repo, s.auto_update)?.is_none() {
        return Ok(false);
    }
    let current = std::env::current_exe()?;
    ensure!(
        same_name(&current, APP),
        "Keep the app named Cineso.exe to install updates."
    );
    let helper = current.with_file_name(BACKUP);
    let bytes = read_executable(&current)?;
    let _locked = locked_copy(&helper, &bytes)
        .context("Cannot prepare the backup. Keep Cineso in a writable folder.")?;
    let mut cmd = Command::new(&helper);
    cmd.arg(HELPER).arg(std::process::id().to_string());
    if startup {
        cmd.arg("--startup");
    }
    cmd.spawn().context("Could not start the update helper.")?;
    Ok(true)
}
fn wait_for_exit(pid: u32) -> Result<()> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, WAIT_OBJECT_0},
        System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    };
    // A process that has already exited no longer has an openable PID.
    // We request synchronization only. Never terminate another process.
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            ensure!(
                GetLastError() == ERROR_INVALID_PARAMETER,
                "Could not wait for Cineso to exit."
            );
        } else {
            let outcome = WaitForSingleObject(h, 30000);
            CloseHandle(h);
            ensure!(
                outcome == WAIT_OBJECT_0,
                "Cineso is still running. Update deferred."
            );
        }
    }
    Ok(())
}
fn start(path: &Path, startup: bool, fallback: bool) -> Result<()> {
    let mut cmd = Command::new(path);
    if startup {
        cmd.arg("--startup");
    }
    if fallback {
        cmd.arg(SKIP);
    }
    cmd.spawn().context("Failed to launch Cineso.")?;
    Ok(())
}
fn apply(
    dir: &Path,
    s: &config::Settings,
    target: &Path,
    previous: &[u8],
    startup: bool,
) -> Result<()> {
    let (_, bytes) =
        pending(dir, &s.update_repo, s.auto_update)?.context("No verified update queued.")?;
    let launched = locked_copy(target, &bytes).and_then(|_guard| start(target, startup, false));
    if launched.is_err() && read_executable(target)? == bytes {
        let _rollback = locked_copy(target, previous)
            .context("Could not restore Cineso. Open Cineso.previous.exe.")?;
    }
    launched
}
pub fn finish_if_helper() -> Result<bool> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(HELPER)) {
        return Ok(false);
    }
    let pid = args
        .next()
        .and_then(|p| p.to_str()?.parse::<u32>().ok())
        .context("Missing update parent.")?;
    let startup = args.any(|a| a == "--startup");
    let helper = std::env::current_exe()?;
    ensure!(same_name(&helper, BACKUP), "Unexpected update helper.");
    wait_for_exit(pid)?;
    let target = helper.with_file_name(APP);
    let old = read_executable(&helper)?;
    // No caller-supplied path. A stale helper cannot replace a different app.
    ensure!(
        read_executable(&target)? == old,
        "Cineso has changed. Update cancelled."
    );
    let root = config::data_root();
    let dir = config::profile(&root);
    let result = config::open(&dir)
        .and_then(|db| config::load(&db, &root))
        .and_then(|s| apply(&dir, &s, &target, &old, startup));
    if result.is_err() {
        ensure!(
            read_executable(&target)? == old,
            "Could not confirm the original binary. Open Cineso.previous.exe."
        );
        start(&target, startup, true)?;
    }
    Ok(true)
}
pub fn initial(root: &Path, s: &config::Settings, startup: bool) -> Result<Option<Status>> {
    let fallback = std::env::args_os().any(|x| x == SKIP);
    if fallback || same_name(&std::env::current_exe()?, BACKUP) {
        return Ok(Some(Status {
            failed: true,
            message: "Using the previous version. Check for updates to retry.".into(),
            ..Default::default()
        }));
    }
    match handoff(root, s, startup) {
        Ok(true) => Ok(None),
        Ok(false) => Ok(Some(Status::default())),
        Err(e) => Ok(Some(Status::error(e))),
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
