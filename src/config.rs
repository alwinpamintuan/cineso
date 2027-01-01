use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    net::Ipv4Addr,
    path::{Path, PathBuf},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub fn data_root() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LocalAppData"))
}
// Use a stable profile through updates. Retain all data for early preview users.
pub fn profile(root: &Path) -> PathBuf {
    let current = root.join("Cineso/Desktop");
    let preview = root.join("Cineso3");
    if !current.join("cineso.db").is_file() && preview.join("cineso.db").is_file() {
        return preview;
    }
    current
}
pub fn addresses() -> Vec<String> {
    let mut ips = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(ip) if ip.is_private() => Some(ip.to_string()),
            _ => None,
        })
        .collect::<Vec<_>>();
    ips.sort();
    ips.dedup();
    if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0")
        && s.connect("192.0.2.1:80").is_ok()
        && let Ok(local) = s.local_addr()
    {
        ips.sort_by_key(|ip| ip != &local.ip().to_string());
    }
    ips.push("127.0.0.1".into());
    ips
}
pub fn token() -> String {
    format!("{:032x}", rand::random::<u128>())
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub source: String,
    pub sort: String,
    #[serde(default)]
    pub rule: String,
    pub enabled: bool,
}
impl Row {
    fn new(id: &str, name: &str, kind: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            source: String::new(),
            sort: "title".into(),
            rule: String::new(),
            enabled: true,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub folder: String,
    pub extra: Vec<String>,
    pub rows: Vec<Row>,
    pub ip: String,
    pub port: u16,
    pub online: bool,
    pub key: String,
    pub startup: bool,
    pub auto_share: bool,
    pub auto_update: bool,
    pub update_repo: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: String::new(),
            extra: vec![],
            rows: vec![
                Row::new("shared", "Movies", "movie"),
                Row::new("shows", "TV shows", "series"),
            ],
            ip: addresses()[0].clone(),
            port: 18470,
            online: false,
            key: token(),
            startup: false,
            auto_share: false,
            auto_update: true,
            update_repo: crate::updates::DEFAULT_REPO.into(),
        }
    }
}
impl Settings {
    pub fn folders(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.folder)
            .chain(self.extra.iter())
            .filter(|s| !s.is_empty())
    }
    pub fn base(&self) -> String {
        format!("http://{}:{}/{}", self.ip, self.port, self.key)
    }
    pub fn validate(&self) -> Result<()> {
        crate::updates::repository(&self.update_repo)?;
        let mut used = std::collections::HashSet::new();
        for row in &self.rows {
            ensure!(
                !row.id.is_empty()
                    && row
                        .id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    && used.insert(&row.id),
                "Each row needs a unique ID."
            );
            ensure!(
                !row.name.trim().is_empty() && row.name.chars().count() <= 60,
                "Enter a row name up to 60 characters."
            );
            ensure!(
                matches!(
                    row.rule.as_str(),
                    "" | "hdr4k" | "dv" | "new" | "anime" | "subs"
                ),
                "Choose a collection rule."
            );
            ensure!(
                matches!(row.kind.as_str(), "movie" | "series")
                    && matches!(
                        row.sort.as_str(),
                        "title" | "recent" | "year" | "quality" | "added"
                    ),
                "Choose a row type and order."
            );
            ensure!(
                row.source.is_empty() || self.folders().any(|p| p == &row.source),
                "Select an existing folder for each row."
            );
        }
        ensure!(
            self.rows.iter().any(|r| r.enabled),
            "Keep at least one row visible."
        );
        let ip = self
            .ip
            .parse::<Ipv4Addr>()
            .context("Choose an IPv4 address on this computer.")?;
        ensure!(
            ip.is_private() || ip == Ipv4Addr::LOCALHOST,
            "Use a private network address."
        );
        ensure!(self.port >= 1024, "Choose a port from 1024 to 65535.");
        ensure!(
            self.key.len() == 32 && self.key.bytes().all(|x| x.is_ascii_hexdigit()),
            "Invalid link. Reset the link."
        );
        ensure!(
            !self.auto_share || self.startup,
            "Turn on launch at sign-in first."
        );
        Ok(())
    }
    pub fn public(&self) -> serde_json::Value {
        let mut obj = serde_json::to_value(self).unwrap();
        obj.as_object_mut().unwrap().remove("key");
        obj
    }
}
pub fn open(dir: &Path) -> Result<Connection> {
    fs::create_dir_all(dir)?;
    let db = Connection::open(dir.join("cineso.db"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS config (id INTEGER PRIMARY KEY, prefs TEXT NOT NULL);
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
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn startup(on: bool) -> Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
    if on {
        let cmd = format!("\"{}\" --startup", std::env::current_exe()?.display());
        key.set_value("Cineso", &cmd)?;
    } else if let Err(e) = key.delete_value("Cineso")
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e.into());
    }
    Ok(())
}
