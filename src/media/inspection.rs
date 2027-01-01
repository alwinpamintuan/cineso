//! Cache inspection results by file identity and apply them to stream ordering.
use super::ffprobe::inspect;
pub use super::ffprobe::probe_path;
pub use super::metadata::{Media, Track, parse};
use crate::library::{Movie, Video, digest, rank};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn cache_key(v: &Video) -> String {
    digest(&format!(
        "info-v2\0{}\0{}\0{}",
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
