//! Versioned JSON for library preferences and individual titles. Never import device or update settings.
use super::{Row, Settings, Sources};
use crate::{library::personal::Note, media::artwork};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::Path,
};

#[derive(Serialize, Deserialize, Default)]
struct Archive {
    version: u8,
    folders: Vec<String>,
    sources: Sources,
    rows: Vec<Row>,
    #[serde(default)]
    preference: super::Preference,
    matches: Vec<(String, i64, String)>,
    entries: BTreeMap<String, Note>,
    slots: Vec<(String, String, u32)>,
    images: BTreeMap<String, String>,
}
const LIMIT: u64 = 256 * 1024 * 1024;
fn write(file: &Path, a: &Archive) -> Result<()> {
    ensure!(
        file.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json")),
        "Save as a new .json file."
    );
    let data = serde_json::to_vec_pretty(a)?;
    ensure!(
        data.len() as u64 <= LIMIT,
        "The library backup exceeds 256 MB."
    );
    let mut output = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(file)
        .context("Choose an unused filename. Existing files stay untouched.")?;
    output.write_all(&data)?;
    output.sync_all()?;
    Ok(())
}
fn read(file: &Path) -> Result<Archive> {
    ensure!(
        file.metadata()?.len() <= LIMIT,
        "Choose a backup under 256 MB."
    );
    let a: Archive = serde_json::from_reader(fs::File::open(file)?.take(LIMIT))?;
    ensure!(a.version == 1, "Unsupported Cineso backup.");
    for n in a.entries.values() {
        n.validate()?;
    }
    Ok(a)
}
fn collect(a: &mut Archive, dir: &Path) -> Result<()> {
    for row in &a.rows {
        if let Some(id) = row.collection.art.strip_prefix("art:")
            && !a.images.contains_key(id)
        {
            let (_, bytes) = artwork::read(dir, id)?;
            a.images.insert(id.to_owned(), STANDARD.encode(bytes));
        }
    }
    for note in a.entries.values() {
        for key in [&note.cover, &note.background, &note.logo] {
            if let Some(id) = key.strip_prefix("art:")
                && !a.images.contains_key(id)
            {
                let (_, bytes) = artwork::read(dir, id)?;
                a.images.insert(id.to_owned(), STANDARD.encode(bytes));
            }
        }
    }
    Ok(())
}
fn images(a: &mut Archive, dir: &Path) -> Result<()> {
    for note in a.entries.values_mut() {
        for key in [&mut note.cover, &mut note.background, &mut note.logo] {
            if let Some(id) = key.strip_prefix("art:") {
                let data = a.images.get(id).context("Missing custom artwork.")?;
                *key = artwork::custom(dir, &STANDARD.decode(data)?)?;
            }
        }
    }
    Ok(())
}
pub fn export_note(note: Note, dir: &Path, file: &Path) -> Result<()> {
    let mut a = Archive {
        version: 1,
        ..Default::default()
    };
    note.validate()?;
    a.entries.insert("title".into(), note);
    collect(&mut a, dir)?;
    write(file, &a)
}
pub fn import_note(dir: &Path, file: &Path) -> Result<Note> {
    let mut a = read(file)?;
    ensure!(
        a.folders.is_empty() && a.entries.len() == 1,
        "Choose a title metadata file."
    );
    images(&mut a, dir)?;
    a.entries
        .remove("title")
        .context("Choose a title metadata file.")
}
pub fn export(db: &Connection, s: &Settings, dir: &Path, file: &Path) -> Result<()> {
    let mut a = Archive {
        version: 1,
        folders: s.folders().cloned().collect(),
        sources: s.sources.clone(),
        rows: s.rows.clone(),
        preference: s.preference,
        ..Default::default()
    };
    for source in a.sources.values_mut() {
        source.share = false;
        source.search = false;
        source.history = false;
    }
    let mut q = db.prepare("SELECT id,entry FROM notes")?;
    for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (id, s) = row?;
        a.entries.insert(id, serde_json::from_str(&s)?);
    }
    a.slots = db
        .prepare("SELECT album,clip,number FROM slots")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    a.matches = db
        .prepare("SELECT query,stamp,metadata FROM matches")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    collect(&mut a, dir)?;
    write(file, &a)
}
pub fn restore(db: &Connection, current: &Settings, dir: &Path, file: &Path) -> Result<Settings> {
    let mut a = read(file)?;
    ensure!(
        !a.rows.is_empty()
            && a.folders
                .iter()
                .all(|p| Path::new(p).is_absolute() && Path::new(p).parent().is_some()),
        "Choose a library backup with valid paths."
    );
    let mut s = current.clone();
    s.folder = a.folders.first().cloned().unwrap_or_default();
    s.extra = a.folders.iter().skip(1).cloned().collect();
    s.preference = a.preference;
    for row in &mut a.rows {
        if let Some(id) = row.collection.art.strip_prefix("art:") {
            let bytes = a.images.get(id).context("Missing collection artwork.")?;
            row.collection.art = artwork::custom(dir, &STANDARD.decode(bytes)?)?;
        }
    }
    s.rows = a.rows.clone();
    s.sources = a.sources.clone();
    for source in s.sources.values_mut() {
        source.share = false;
        source.search = false;
        source.history = false;
    }
    s.online = false;
    s.auto_share = false;
    s.links.clear();
    s.key = super::token();
    s.validate()?;
    images(&mut a, dir)?;
    let tx = db.unchecked_transaction()?;
    tx.execute_batch("DELETE FROM slots; DELETE FROM notes; DELETE FROM matches;")?;
    for (key, ts, raw) in a.matches {
        ensure!(
            serde_json::from_str::<serde_json::Value>(&raw)?.is_object(),
            "Invalid saved match."
        );
        tx.execute(
            "INSERT INTO matches VALUES(?1,?2,?3)",
            params![key, ts, raw],
        )?;
    }
    for (album, clip, n) in a.slots {
        ensure!(n > 0 && n < i32::MAX as u32, "Invalid episode index.");
        tx.execute(
            "INSERT INTO slots VALUES(?1,?2,?3)",
            params![album, clip, n],
        )?;
    }
    for (id, note) in a.entries {
        note.put(&tx, &id)?
    }
    super::save(&tx, &s)?;
    tx.commit()?;
    Ok(s)
}
