//! Serializable settings and validation shared by the desktop and server.
pub mod backup;
mod store;
mod windows;

pub use store::{load, open, profile, save};
pub use windows::{addresses, data_root, startup};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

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

#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Source {
    pub kind: String,
    pub share: bool,
    pub search: bool,
    pub history: bool,
    pub seasons: Vec<u32>,
}
impl Source {
    pub fn personal(&self) -> bool {
        matches!(self.kind.as_str(), "films" | "memories" | "videos")
    }
}
pub type Sources = std::collections::BTreeMap<String, Source>;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub folder: String,
    pub extra: Vec<String>,
    pub sources: Sources,
    pub links: std::collections::BTreeMap<String, String>,
    pub rows: Vec<Row>,
    pub ip: String,
    pub port: u16,
    pub online: bool,
    pub key: String,
    pub startup: bool,
    pub auto_share: bool,
    pub auto_update: bool,
    pub idle_install: bool,
    pub prevent_sleep: bool,
    pub keep_history: bool,
    pub update_repo: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: String::new(),
            extra: vec![],
            sources: Default::default(),
            links: Default::default(),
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
            idle_install: true,
            prevent_sleep: false,
            keep_history: true,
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

    pub fn personal(&self, path: &str) -> bool {
        self.sources.get(path).is_some_and(Source::personal)
    }

    // Only Rust ever creates or reads link secrets. Removing a grant revokes its key.
    pub fn grant(&mut self, previous: &Settings, rotate: Option<&str>) {
        self.links.clear();
        for (p, source) in &self.sources {
            if source.personal() && source.share {
                let key = previous
                    .links
                    .get(p)
                    .filter(|_| Some(p.as_str()) != rotate)
                    .cloned()
                    .unwrap_or_else(token);
                self.links.insert(p.clone(), key);
            }
        }
    }
    pub fn private_base(&self, path: &str) -> Option<String> {
        self.links
            .get(path)
            .filter(|_| {
                self.sources
                    .get(path)
                    .is_some_and(|s| s.personal() && s.share)
            })
            .map(|key| format!("http://{}:{}/{}", self.ip, self.port, key))
    }

    pub fn base(&self) -> String {
        format!("http://{}:{}/{}", self.ip, self.port, self.key)
    }

    pub fn validate(&self) -> Result<()> {
        crate::updates::repository(&self.update_repo)?;
        let mut secrets = std::collections::HashSet::from([self.key.as_str()]);
        for (p, src) in &self.sources {
            ensure!(
                self.folders().any(|f| f == p)
                    && matches!(
                        src.kind.as_str(),
                        "mixed" | "movies" | "shows" | "anime" | "films" | "memories" | "videos"
                    ),
                "Select a library type for each folder."
            );
            ensure!(
                src.seasons.len() <= 200 && src.seasons.iter().all(|n| (1..=10000).contains(n)),
                "Use positive episode counts per season."
            );
            if src.personal() && src.share {
                let key = self.links.get(p).context("New personal link required.")?;
                ensure!(
                    key.len() == 32
                        && key.bytes().all(|x| x.is_ascii_hexdigit())
                        && secrets.insert(key.as_str()),
                    "Invalid personal link."
                );
            }
        }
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
                row.source.is_empty()
                    || (!self.personal(&row.source) && self.folders().any(|p| p == &row.source)),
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
        obj.as_object_mut().unwrap().remove("links");
        obj
    }
}
