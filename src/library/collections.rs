//! One matcher and sorter for editor previews, desktop shelves and HTTP catalogs.
use super::{Library, Movie, Video, health, norm, rank};
use crate::{
    config::{Filter, Preference, Row},
    media::{inspection::Track, subtitles},
};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};
use time::OffsetDateTime;

pub fn priority(pref: Preference, v: &Video) -> (bool, u64, i32) {
    let q = rank(v);
    let band = match pref {
        Preference::Uhd => 2160,
        Preference::Hd => 1080,
        Preference::Compact => 720,
        Preference::Hdr => return (!v.media.as_ref().is_some_and(|m| m.hdr()), 0, -q),
        Preference::Sdr => return (!v.media.as_ref().is_some_and(|m| m.range == "SDR"), 0, -q),
        Preference::Smallest => return (v.size == 0, v.size, -q),
        Preference::Best => return (false, 0, -q),
    };
    // Highest resolution within the requested band. Otherwise prefer the nearest larger one.
    (q == 0, if q > band { q as u64 } else { 0 }, -q)
}
fn lang(text: &str) -> String {
    let raw = text.trim().to_lowercase();
    subtitles::language(&raw).unwrap_or(&raw).to_owned()
}
fn audio(r: &Filter, t: &Track) -> bool {
    if r.field == "language" {
        return lang(&r.value) == lang(&t.language);
    }
    let value = norm(&r.value);
    if value.is_empty() {
        return false;
    }
    let codec = norm(&t.codec);
    match value.as_str() {
        "atmos" => codec.contains("atmos") || norm(&t.label).contains("atmos"),
        "dts" => codec.starts_with("dts"),
        _ => {
            codec == value
                || codec.strip_suffix("atmos") == Some(&value)
                || norm(&t.layout) == value
        }
    }
}
fn numeric(r: &Filter, n: f64) -> bool {
    let Ok(target) = r.value.parse::<f64>() else {
        return false;
    };
    n > 0.
        && match r.op.as_str() {
            "eq" => n == target,
            "min" => n >= target,
            "max" => n <= target,
            "under" => n < target,
            _ => false,
        }
}
fn when(r: &Filter, day: &str, today: &str) -> bool {
    if day.len() != 10 {
        return false;
    }
    if r.op == "days" {
        let days = r.value.parse::<u32>().unwrap_or(0).saturating_sub(1);
        let start =
            (OffsetDateTime::now_utc().date() - time::Duration::days(days.into())).to_string();
        return day >= start.as_str() && day <= today;
    }
    if r.op == "from" {
        day >= r.value.as_str()
    } else {
        day <= r.value.as_str()
    }
}
fn test(r: &Filter, m: &Movie, v: &Video, complete: Option<bool>, today: &str) -> bool {
    let media = v.media.as_ref();
    match r.field.as_str() {
        "quality" => numeric(
            r,
            match rank(v) {
                7680 => 4320,
                1079 => 1080,
                q => q,
            } as f64,
        ),
        "range" => media.is_some_and(|i| {
            if r.value == "HDR" {
                i.hdr()
            } else {
                i.range == r.value
            }
        }),
        "audio" | "language" => media.is_some_and(|i| i.audio.iter().any(|t| audio(r, t))),
        "subtitles" => {
            let target = lang(&r.value);
            v.subtitles.iter().any(|t| lang(&t.lang) == target)
                || media.is_some_and(|i| i.embedded.iter().any(|t| lang(&t.language) == target))
        }
        "genre" => m.meta["genres"].as_array().is_some_and(|list| {
            list.iter()
                .any(|g| g.as_str().is_some_and(|s| norm(s) == norm(&r.value)))
        }),
        "episodes" => complete.is_some_and(|ok| ok == (r.value == "complete")),
        "minutes" => {
            let seconds = media.map(|i| i.duration).unwrap_or_default();
            let runtime = if seconds > 0. {
                seconds / 60.
            } else if m.kind() == "movie" {
                m.meta["runtime"]
                    .as_str()
                    .and_then(|s| s.trim().strip_suffix('m'))
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or_default()
            } else {
                0.
            };
            numeric(r, runtime)
        }
        "year" => numeric(r, year(m) as f64),
        "recorded" => m.meta["date"]
            .as_str()
            .is_some_and(|date| when(r, date, today)),
        "added" | "modified" => {
            let stamp = if r.field == "added" {
                v.added
            } else {
                v.modified
            };
            stamp > 0
                && OffsetDateTime::from_unix_timestamp(stamp as i64)
                    .is_ok_and(|d| when(r, &d.date().to_string(), today))
        }
        _ => false,
    }
}
fn year(m: &Movie) -> u64 {
    m.meta["releaseInfo"]
        .as_str()
        .and_then(|s| s.get(..4))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}
fn accepted(row: &Row, m: &Movie, v: &Video, complete: Option<bool>, today: &str) -> bool {
    if !health::accepts(row, m, v) {
        return false;
    }
    let c = &row.collection;
    if c.filters.is_empty() {
        return true;
    }
    if c.any {
        return c.filters.iter().any(|r| test(r, m, v, complete, today));
    }
    // Audio format and language must describe the same track on the same copy.
    let mut tracks = c
        .filters
        .iter()
        .filter(|r| matches!(r.field.as_str(), "language" | "audio"))
        .peekable();
    if tracks.peek().is_some()
        && !v.media.as_ref().is_some_and(|info| {
            info.audio
                .iter()
                .any(|t| tracks.clone().all(|r| audio(r, t)))
        })
    {
        return false;
    }
    c.filters
        .iter()
        .filter(|r| !matches!(r.field.as_str(), "language" | "audio"))
        .all(|r| test(r, m, v, complete, today))
}

fn completeness<'a>(row: &Row, items: &[&'a Movie]) -> HashMap<&'a str, bool> {
    let mut groups: HashMap<&str, Vec<&Movie>> = HashMap::new();
    if row.collection.filters.iter().any(|r| r.field == "episodes") {
        for m in items {
            groups.entry(m.catalog_id()).or_default().push(m);
        }
    }
    groups
        .into_iter()
        .filter_map(|(id, movies)| {
            let regular = movies.iter().flat_map(|m| &m.versions).any(|v| {
                (row.source.is_empty() || v.source == row.source)
                    && v.episodes.iter().any(|(s, e)| *s > 0 && *e > 0)
            });
            regular.then(|| (id, health::missing_for(&movies, &row.source).is_empty()))
        })
        .collect()
}

pub fn select<'a>(
    row: &Row,
    lib: &'a Library,
    query: &str,
    include: impl Fn(&Movie) -> bool,
) -> Vec<&'a Movie> {
    let items = lib
        .movies
        .iter()
        .filter(|m| m.kind() == row.kind && include(m))
        .collect::<Vec<_>>();
    let gaps = completeness(row, &items);
    let today = OffsetDateTime::now_utc().date().to_string();
    let picks = row
        .collection
        .picks
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect::<HashMap<_, _>>();
    let mut results = Vec::new();
    for m in items {
        let name = norm(m.meta["name"].as_str().unwrap_or_default());
        if !query.is_empty() && !name.contains(query) {
            continue;
        }
        let index = if row.collection.mode == "picks" {
            let pos = std::iter::once(&m.id)
                .chain(&m.ids)
                .filter_map(|k| picks.get(k.as_str()))
                .min();
            let Some(n) = pos else { continue };
            *n
        } else {
            0
        };
        let complete = gaps.get(m.catalog_id()).copied();
        let score = m
            .versions
            .iter()
            .filter(|v| accepted(row, m, v, complete, &today))
            .map(|v| match row.sort.as_str() {
                "recorded" => m.meta["date"]
                    .as_str()
                    .and_then(|s| s.replace('-', "").parse().ok())
                    .unwrap_or(0),
                "year" => year(m),
                "recent" => v.modified,
                "added" => v.added,
                "quality" => rank(v) as u64,
                _ => 0,
            })
            .max();
        if let Some(n) = score {
            results.push((
                (
                    if row.sort == "manual" { index } else { 0 },
                    Reverse(n),
                    name,
                    &m.id,
                ),
                m,
            ))
        }
    }
    results.sort_by(|a, b| a.0.cmp(&b.0));
    let mut seen = HashSet::new();
    results
        .into_iter()
        .filter_map(|(_, m)| seen.insert(m.catalog_id()).then_some(m))
        .collect()
}
pub fn preview<'a>(row: &Row, all: &'a Library) -> Vec<&'a Movie> {
    let lib = if row.collection.personal {
        let Some(lib) = all.private.get(&row.source) else {
            return vec![];
        };
        lib
    } else {
        all
    };
    select(row, lib, "", |_| true)
}
