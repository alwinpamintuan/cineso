//! Restart policy, backup helper and replacement of the Windows executable.
use super::{
    APP, MAX, Status,
    cache::{atomic_write, pending},
};
use crate::config;
use anyhow::{Context, Result, ensure};
use std::{
    fs::{File, OpenOptions},
    io::Read,
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::Command,
};

const BACKUP: &str = "Cineso.previous.exe";
const HELPER: &str = "--finish-cineso-update";
const SKIP: &str = "--skip-update-once";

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

pub(super) fn locked_copy(path: &Path, data: &[u8]) -> Result<File> {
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

// Preserve tray-only restarts independently from Windows sign-in. A user who
// stopped sharing before the idle interval must never auto-share on relaunch.
pub const TRAY_ONLY: &str = "--resume-tray";

pub fn idle_handoff(root: &Path, s: &config::Settings) -> Result<bool> {
    prepare(root, s, Some(TRAY_ONLY))
}

/// This must run before starting the server or with sharing off.
pub fn handoff(root: &Path, s: &config::Settings, startup: bool) -> Result<bool> {
    prepare(root, s, startup.then_some("--startup"))
}

fn prepare(root: &Path, s: &config::Settings, resume: Option<&str>) -> Result<bool> {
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
    if let Some(flag) = resume {
        cmd.arg(flag);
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

fn start(path: &Path, resume: Option<&str>, fallback: bool) -> Result<()> {
    let mut cmd = Command::new(path);
    if let Some(flag) = resume {
        cmd.arg(flag);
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
    resume: Option<&str>,
) -> Result<()> {
    let (_, bytes) =
        pending(dir, &s.update_repo, s.auto_update)?.context("No verified update queued.")?;
    let launched = locked_copy(target, &bytes).and_then(|_guard| start(target, resume, false));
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
    let resume = args.find_map(|a| {
        if a == "--startup" {
            Some("--startup")
        } else if a == TRAY_ONLY {
            Some(TRAY_ONLY)
        } else {
            None
        }
    });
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
        .and_then(|s| apply(&dir, &s, &target, &old, resume));
    if result.is_err() {
        ensure!(
            read_executable(&target)? == old,
            "Could not confirm the original binary. Open Cineso.previous.exe."
        );
        start(&target, resume, true)?;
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
