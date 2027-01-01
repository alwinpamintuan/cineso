//! Serializable settings and validation shared by the desktop and server.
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
