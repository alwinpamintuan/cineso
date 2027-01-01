//! SQLite settings storage and one-time imports from earlier profiles.
use super::Settings;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use std::{
    fs,
    path::{Path, PathBuf},
};

// Use a stable profile through updates. Retain all data for early preview users.
pub fn profile(root: &Path) -> PathBuf {
    let current = root.join("Cineso/Desktop");
    let preview = root.join("Cineso3");
    if !current.join("cineso.db").is_file() && preview.join("cineso.db").is_file() {
        return preview;
    }
    current
}

pub fn open(dir: &Path) -> Result<Connection> {
    fs::create_dir_all(dir)?;
    let db = Connection::open(dir.join("cineso.db"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS config (id INTEGER PRIMARY KEY, prefs TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS notes(id TEXT PRIMARY KEY, entry TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS slots(album TEXT,clip TEXT,number INTEGER,PRIMARY KEY(album,clip),UNIQUE(album,number));
      CREATE TABLE IF NOT EXISTS matches (query TEXT PRIMARY KEY, stamp INTEGER NOT NULL, metadata TEXT NOT NULL);")?;
    Ok(db)
}

pub fn load(db: &Connection, root: &Path) -> Result<Settings> {
    let prefs: Option<String> = db
        .query_row("SELECT prefs FROM config WHERE id=1", [], |r| r.get(0))
        .optional()?;
    if let Some(raw) = prefs {
        return Ok(serde_json::from_str(&raw)?);
    }
    // Import once. Never write to the older installation or inherit its sign-in switches.
    for old_path in [
        root.join("Cineso2/cineso.db"),
        root.join("Cineso/cineso.db"),
    ] {
        if !old_path.is_file() {
            continue;
        }
        let legacy =
            Connection::open_with_flags(old_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let raw: Option<String> = legacy
            .query_row("SELECT prefs FROM config WHERE id=1", [], |r| r.get(0))
            .optional()?;
        if let Some(raw) = raw {
            let mut s: Settings = serde_json::from_str(&raw)?;
            s.startup = false;
            s.auto_share = false;
            let tx = db.unchecked_transaction()?;
            let mut query = legacy.prepare("SELECT query,stamp,metadata FROM matches")?;
            let mut entries = query.query([])?;
            while let Some(row) = entries.next()? {
                tx.execute(
                    "INSERT OR IGNORE INTO matches VALUES(?1,?2,?3)",
                    rusqlite::params![
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?
                    ],
                )?;
            }
            save(&tx, &s)?;
            tx.commit()?;
            return Ok(s);
        }
    }
    let mut s = Settings::default();
    if let Ok(raw) = fs::read(root.join("NuvioShare/settings.json"))
        && let Ok(old) = serde_json::from_slice::<Settings>(&raw)
        && old.validate().is_ok()
    {
        s = old;
        s.startup = false;
        s.auto_share = false;
    }
    save(db, &s)?;
    Ok(s)
}

pub fn save(db: &Connection, s: &Settings) -> Result<()> {
    s.validate()?;
    db.execute(
        "INSERT OR REPLACE INTO config VALUES(1,?1)",
        [serde_json::to_string(s)?],
    )?;
    Ok(())
}
