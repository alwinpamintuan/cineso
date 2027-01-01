//! Stage a verified package and revalidate it on every read.
use super::{
    CURRENT, MAX, META_MAX, PUBLIC_KEY,
    verification::{Manifest, version},
};
use crate::config;
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub(super) fn cache_path(dir: &Path, repo: &str) -> PathBuf {
    dir.join(format!(
        "release-{:x}.pending",
        Sha256::digest(repo.as_bytes())
    ))
}

pub(super) fn atomic_write(path: &Path, parts: &[&[u8]]) -> Result<()> {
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

pub(super) fn stage(
    dir: &Path,
    repo: &str,
    manifest: &Manifest,
    bytes: &[u8],
    manual: bool,
) -> Result<()> {
    manifest.check_file(bytes)?;
    let line = serde_json::to_vec(&(manual, manifest))?;
    atomic_write(&cache_path(dir, repo), &[&line, b"\n", bytes])
        .context("Could not save the update. Check free disk space.")
}

pub(super) fn pending(dir: &Path, repo: &str, auto: bool) -> Result<Option<(String, Vec<u8>)>> {
    pending_with_key(dir, repo, auto, PUBLIC_KEY)
}

pub(super) fn pending_with_key(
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
