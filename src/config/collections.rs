//! Validated shelf definitions and a portable format with no local connection settings.
use super::{Row, token};
use crate::media::artwork;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::Path,
};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Collection {
    pub mode: String,
    pub personal: bool,
    pub art: String,
    pub picks: Vec<String>,
    pub filters: Vec<Filter>,
    pub any: bool,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    pub field: String,
    pub op: String,
    pub value: String,
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preference {
    #[default]
    Best,
    Uhd,
    Hd,
    Compact,
    Smallest,
    Hdr,
    Sdr,
}

impl Filter {
    pub fn valid(&self, kind: &str) -> bool {
        let v = self.value.as_str();
        let op = self.op.as_str();
        let compare = matches!(op, "min" | "max" | "eq" | "under");
        let in_range = |low, high| v.parse::<u32>().is_ok_and(|n| (low..=high).contains(&n));
        if v.trim().is_empty() || v.chars().count() > 80 || v.chars().any(char::is_control) {
            return false;
        }
        match self.field.as_str() {
            "quality" => compare && matches!(v, "480" | "720" | "1080" | "2160" | "4320"),
            "range" => {
                op == "eq"
                    && matches!(
                        v,
                        "HDR" | "HDR (PQ)" | "HDR10+" | "Dolby Vision" | "HLG" | "SDR"
                    )
            }
            "audio" | "language" | "subtitles" | "genre" => op == "eq",
            "minutes" => compare && in_range(1, 10080),
            "year" => compare && in_range(1800, 2200),
            "added" | "modified" | "recorded" => match op {
                "days" => in_range(1, 36500),
                "from" | "until" => crate::library::personal::date(v).as_deref() == Some(v),
                _ => false,
            },
            "episodes" => kind == "series" && op == "eq" && matches!(v, "complete" | "missing"),
            _ => false,
        }
    }
}
fn pick_id(id: &str, personal: bool) -> bool {
    if personal {
        let raw = id
            .strip_prefix("cp_album_")
            .or_else(|| id.strip_prefix("cp_"));
        return raw.is_some_and(|x| {
            let key = x.strip_suffix("_reel").unwrap_or(x);
            matches!(key.len(), 24 | 28) && key.bytes().all(|b| b.is_ascii_hexdigit())
        });
    }
    if let Some(hash) = id.strip_prefix("ns_") {
        return hash.len() == 24 && hash.bytes().all(|x| x.is_ascii_hexdigit());
    }
    id.strip_prefix("tt")
        .or_else(|| id.strip_prefix("tmdb:"))
        .is_some_and(|n| (1..=22).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit()))
}
impl Row {
    pub fn validate_collection(&self) -> Result<()> {
        let c = &self.collection;
        ensure!(
            matches!(self.kind.as_str(), "movie" | "series")
                && matches!(
                    self.rule.as_str(),
                    "" | "hdr4k" | "dv" | "new" | "anime" | "subs"
                ),
            "Choose a valid row type and preset."
        );
        ensure!(
            matches!(
                self.sort.as_str(),
                "manual" | "title" | "recent" | "year" | "quality" | "added"
            ),
            "Choose a row order."
        );
        ensure!(
            !c.personal
                || (!self.source.is_empty()
                    && !matches!(
                        self.id.as_str(),
                        "clips" | "albums" | "today" | "favorites" | "reels"
                    )),
            "Choose a personal folder for this collection."
        );
        ensure!(
            c.art.is_empty() || c.art.strip_prefix("art:").is_some_and(artwork::valid),
            "Select a local image."
        );
        ensure!(
            c.filters.len() <= 16 && c.filters.iter().all(|r| r.valid(&self.kind)),
            "Check the collection rules. Use up to 16 valid conditions."
        );
        ensure!(
            c.picks.len() <= 10000
                && c.picks.iter().all(|id| pick_id(id, c.personal))
                && c.picks.iter().collect::<HashSet<_>>().len() == c.picks.len(),
            "Choose distinct titles within one library."
        );
        match c.mode.as_str() {
            "" => ensure!(
                *c == Collection::default() && self.sort != "manual",
                "Invalid plain row."
            ),
            "smart" => ensure!(
                c.picks.is_empty() && self.sort != "manual",
                "Smart collections use rules and a sort order."
            ),
            "picks" => ensure!(
                c.filters.is_empty() && self.rule.is_empty() && !c.picks.is_empty(),
                "Choose at least one title for your collection."
            ),
            _ => anyhow::bail!("Choose smart or hand-picked."),
        }
        Ok(())
    }
}

// Deliberately narrower than Row. A portable definition never contains the source path,
// art file, access keys, row ID, device settings or media filenames.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    format: String,
    name: String,
    kind: String,
    sort: String,
    preset: String,
    mode: String,
    scope: String,
    any: bool,
    filters: Vec<Filter>,
    picks: Vec<String>,
}
const LIMIT: u64 = 2 * 1024 * 1024;
fn safe(text: &str) -> bool {
    !text.contains("://")
        && !text.contains('\\')
        && !text.contains("//")
        && !text.chars().any(char::is_control)
        && !text
            .as_bytes()
            .windows(32)
            .any(|part| part.iter().all(u8::is_ascii_hexdigit))
}
impl Definition {
    fn check(&self) -> Result<()> {
        ensure!(
            self.format == "cineso-collection-v1"
                && matches!(self.scope.as_str(), "library" | "folder" | "personal")
                && matches!(self.mode.as_str(), "picks" | "smart"),
            "Choose a Cineso collection file."
        );
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 60
                && safe(&self.name)
                && self.filters.iter().all(|f| safe(&f.value)),
            "Remove links, keys or paths from the collection name and rules."
        );
        Ok(())
    }
}
pub fn export(row: &Row, path: &Path) -> Result<()> {
    row.validate_collection()?;
    let c = &row.collection;
    let d = Definition {
        format: "cineso-collection-v1".into(),
        name: row.name.clone(),
        kind: row.kind.clone(),
        sort: row.sort.clone(),
        preset: row.rule.clone(),
        mode: c.mode.clone(),
        scope: if c.personal {
            "personal"
        } else if row.source.is_empty() {
            "library"
        } else {
            "folder"
        }
        .into(),
        any: c.any,
        filters: c.filters.clone(),
        picks: c.picks.clone(),
    };
    d.check()?;
    let bytes = serde_json::to_vec_pretty(&d)?;
    ensure!(
        bytes.len() as u64 <= LIMIT
            && path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("json")),
        "Use a JSON file under 2 MB."
    );
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .context("Choose a new JSON filename.")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}
pub fn import(path: &Path) -> Result<(Row, String)> {
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= LIMIT, "Use a JSON file under 2 MB.");
    let d: Definition = serde_json::from_slice(&data).context("Invalid collection definition.")?;
    d.check()?;
    let mut row = Row {
        id: format!("c{}", &token()[..20]),
        name: d.name,
        kind: d.kind,
        rule: d.preset,
        sort: d.sort,
        source: "unassigned".into(),
        enabled: false,
        collection: Collection {
            mode: d.mode,
            personal: d.scope == "personal",
            picks: d.picks,
            filters: d.filters,
            any: d.any,
            art: String::new(),
        },
    };
    row.validate_collection()?;
    row.source.clear();
    Ok((row, d.scope))
}
