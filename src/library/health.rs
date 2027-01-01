use crate::{
    config::Row,
    library::{Library, Movie, Video},
    media::inspection::{cache_key, now},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    sync::atomic::{AtomicBool, Ordering},
};

pub fn anime(m: &Movie, v: &Video) -> bool {
    let animation = m.meta["genres"]
        .as_array()
        .is_some_and(|list| list.iter().any(|x| x == "Animation"));
    let japan = ["country", "language"].iter().any(|k| {
        m.meta[k]
            .to_string()
            .to_lowercase()
            .split(|c: char| !c.is_alphabetic())
            .any(|w| matches!(w, "jp" | "ja" | "jpn" | "japan" | "japanese"))
    });
    (animation && japan)
        || v.path
            .components()
            .any(|p| p.as_os_str().eq_ignore_ascii_case("anime"))
}

pub fn accepts(row: &Row, m: &Movie, v: &Video) -> bool {
    if !row.source.is_empty() && row.source != v.source {
        return false;
    }
    matches_rule(row.rule.as_str(), m, v)
}

pub const RULES: [&str; 5] = ["hdr4k", "dv", "anime", "new", "subs"];
pub fn matches_rule(rule: &str, m: &Movie, v: &Video) -> bool {
    match rule {
        "hdr4k" => v
            .media
            .as_ref()
            .is_some_and(|i| i.hdr() && (i.width >= 3600 || i.height >= 2100)),
        "dv" => v.media.as_ref().is_some_and(|i| i.range == "Dolby Vision"),
        "anime" => anime(m, v),
        "new" => v.added > 0 && now().saturating_sub(v.added) <= 30 * 86400,
        "subs" => !v.subtitles.is_empty(),
        "" => true,
        _ => false,
    }
}

pub fn gaps(m: &Movie) -> Vec<String> {
    missing_for(&[m], "")
}

pub(super) fn missing_for(group: &[&Movie], folder: &str) -> Vec<String> {
    // Count only seasons present locally. Specials and future releases are not gaps.
    let today = time::OffsetDateTime::now_utc().date().to_string();
    let mut seasons: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for &(s, e) in group
        .iter()
        .flat_map(|m| &m.versions)
        .filter(|v| folder.is_empty() || v.source == folder)
        .flat_map(|v| &v.episodes)
    {
        if s > 0 && e > 0 {
            seasons.entry(s).or_default().insert(e);
        }
    }
    let mut missing = Vec::new();
    for (s, found) in seasons {
        let mut expected = BTreeSet::new();
        let mut catalogued = false;
        for ep in group.iter().flat_map(|m| &m.episode_info) {
            if ep["season"].as_u64() != Some(s.into()) {
                continue;
            }
            if let Some(n) = ep["episode"].as_u64().filter(|n| *n > 0)
                && let Some(date) = ep["released"]
                    .as_str()
                    .and_then(|x| x.get(..10))
                    .filter(|date| date.as_bytes()[4] == b'-' && date.as_bytes()[7] == b'-')
            {
                catalogued = true;
                if date <= today.as_str() {
                    expected.insert(n as u32);
                }
            }
        }
        if !catalogued && let Some(&last) = found.last() {
            expected.extend(1..last);
        }
        for e in expected.difference(&found) {
            missing.push(format!("S{s:02}E{e:02}"))
        }
    }
    missing
}

pub fn candidates(lib: &Library) -> Vec<Value> {
    let mut sizes: BTreeMap<u64, Vec<_>> = BTreeMap::new();
    for v in lib
        .movies
        .iter()
        .flat_map(|m| &m.versions)
        .filter(|v| v.size > 0)
    {
        sizes.entry(v.size).or_default().push(v);
    }
    sizes
        .into_values()
        .filter(|g| g.len() > 1)
        .map(|g| {
            let group = g
                .into_iter()
                .map(|v| {
                    let path = v.path.strip_prefix(&v.root).unwrap_or(&v.path);
                    json!({"id":v.id, "key":cache_key(v), "path":path.display().to_string()})
                })
                .collect();
            Value::Array(group)
        })
        .collect()
}

fn checked_open(v: &Video) -> Result<File> {
    let path = v.path.canonicalize()?;
    ensure!(
        path == v.path && path.starts_with(&v.root),
        "File moved. Rescan first."
    );
    let file = File::open(path)?;
    stable(v, &file)?;
    Ok(file)
}

fn stable(v: &Video, f: &File) -> Result<()> {
    let m = f.metadata()?;
    ensure!(
        m.len() == v.size
            && m.modified()?
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
                == v.stamp,
        "File changed. Rescan first."
    );
    Ok(())
}

pub fn identical(a: &Video, b: &Video, cancel: &AtomicBool) -> Result<bool> {
    ensure!(
        a.path != b.path && a.size == b.size,
        "Choose two distinct files of the same size."
    );
    let (mut x, mut y) = (checked_open(a)?, checked_open(b)?);
    let mut left = a.size;
    let (mut buf1, mut buf2) = (vec![0; 1024 * 1024], vec![0; 1024 * 1024]);
    while left > 0 {
        ensure!(!cancel.load(Ordering::Relaxed), "Comparison cancelled");
        let n = buf1.len().min(left as usize);
        x.read_exact(&mut buf1[..n])?;
        y.read_exact(&mut buf2[..n])?;
        if buf1[..n] != buf2[..n] {
            return Ok(false);
        }
        left -= n as u64;
    }
    stable(a, &x)?;
    stable(b, &y)?;
    Ok(true)
}
