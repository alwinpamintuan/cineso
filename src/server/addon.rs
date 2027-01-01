//! The add-on manifest, external ID formats and stream descriptions.
use crate::{config::Row, library::Video};
use serde_json::{Value, json};

pub(super) fn manifest(rows: &[Row]) -> Value {
    let catalogs = rows
        .iter()
        .filter(|r| r.enabled)
        .map(|r| {
            json!({
                "type": r.kind,
                "id": r.id,
                "name": r.name,
                "extra": [{"name": "search"}, {"name": "skip"}]
            })
        })
        .collect::<Vec<_>>();
    json!({
        "id": "local.nuvio.share",
        "version": env!("CARGO_PKG_VERSION"),
        "name": "Cineso",
        "description": "Movies and TV shows from your personal library.",
        "types": ["movie", "series"],
        "resources": [
            "catalog",
            {"name": "meta", "types": ["movie", "series"], "idPrefixes": ["ns_", "tt", "tmdb:"]},
            {
                "name": "stream",
                "types": ["movie", "series"],
                "idPrefixes": ["ns_", "tt", "tmdb:", "movie:", "series:", "tv:"]
            }
        ],
        "catalogs": catalogs
    })
}

pub(super) fn stream_key(kind: &str, id: &str) -> Option<(String, Option<(u32, u32)>)> {
    let (base, episode) = if kind == "series" {
        let (p, e) = id.rsplit_once(':')?;
        let (series, s) = p.rsplit_once(':')?;
        (series, Some((s.parse().ok()?, e.parse().ok()?)))
    } else {
        (id, None)
    };
    Some((title_key(kind, base)?, episode))
}

pub(super) fn title_key(kind: &str, base: &str) -> Option<String> {
    let base = base.strip_prefix("tmdb:").unwrap_or(base);
    let key = if base.starts_with("tt") || base.starts_with("ns_") || base.starts_with("cp_") {
        base.to_owned()
    } else {
        let n = base
            .strip_prefix(if kind == "movie" { "movie:" } else { "series:" })
            .or_else(|| {
                if kind == "series" {
                    base.strip_prefix("tv:")
                } else {
                    None
                }
            })
            .unwrap_or(base);
        format!("tmdb:{}", n.parse::<u64>().ok()?)
    };
    Some(key)
}

pub fn stream(v: &Video, base: &str, duplicate: bool) -> Value {
    let mut label = if v.quality.is_empty() {
        "Cineso".into()
    } else {
        format!("Cineso  {}", v.quality)
    };
    if let Some(m) = &v.media
        && !m.range.is_empty()
    {
        label.push_str(&format!("  {}", m.range))
    }
    if !v.edition.is_empty() {
        label.push_str(&format!("  /  {}", v.edition));
    }
    if duplicate {
        label.push_str(&format!("  ({:.2} GB)", v.size as f64 / 1e9))
    }
    let captions = v
        .subtitles
        .iter()
        .map(|s| {
            let url = format!("{base}/captions/{}.{}", s.id, s.ext);
            json!({"id":s.id,"lang":s.lang,"label":s.label,"url":url})
        })
        .collect::<Vec<_>>();
    let mut details = Vec::new();
    if let Some(m) = &v.media {
        details.push(m.summary());
    } else if !v.quality.is_empty() {
        details.push("Resolution from filename".to_owned());
    }
    let n = v.media.as_ref().map_or(0, |m| m.embedded.len()) + v.subtitles.len();
    if n > 0 {
        let mut text = format!("{n} subtitle track{}", if n == 1 { "" } else { "s" });
        if !captions.is_empty() {
            text.push_str(&format!("  /  {} external", captions.len()));
        }
        details.push(text);
    }
    details.push(v.name.clone());
    json!({
        "name": label,
        "title": v.name,
        "description": details.join("\n"),
        "url": format!("{base}/play/{}.{}",v.id,v.ext),
        "subtitles": captions,
        "behaviorHints": {"filename":v.name, "videoSize":v.size}
    })
}
