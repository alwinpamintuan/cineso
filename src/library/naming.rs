//! Interpret movie years, release labels and TV season/episode numbering.
use super::{digest, norm};
use regex::Regex;
use std::{path::Path, sync::LazyLock};

pub(super) fn id(s: &str) -> String {
    format!("ns_{}", &digest(s)[..24])
}

static QUALITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(2160p|1080[pi]|720p|480p|4k|8k)\b").unwrap());
static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(19|20)\d\d\b").unwrap());
static EP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(s\d{1,3}e\d+|\d{1,2}x\d{2})").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(bluray|web[ -]?dl|webrip|x26[45]|h26[45]|hevc|hdr|remux)\b").unwrap()
});
static EXTRA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(trailer|bonus|sample|featurette|extras?|deleted scenes?|(cd|disc|disk|part) *\d+)\b",
    )
    .unwrap()
});

pub(super) fn identify(stem: &str, local_id: &str) -> (String, String, Option<(String, String)>) {
    // Release groups often put a bracketed tag before the actual title.
    let stem = stem
        .strip_prefix('[')
        .and_then(|s| s.split_once(']'))
        .map(|(_, rest)| rest.trim_start())
        .filter(|s| !s.is_empty())
        .unwrap_or(stem);
    let clean = stem.replace(['.', '_'], " ");
    let q = QUALITY.find(&clean);
    let quality = q.map(|q| q.as_str().to_lowercase()).unwrap_or_default();
    let trim = &[' ', '[', ']', '(', ')', '-'][..];
    let year = YEAR
        .find_iter(&clean)
        .find(|m| !clean[..m.start()].trim_matches(trim).is_empty());
    let end = year.map(|y| y.start()).unwrap_or_else(|| {
        q.into_iter()
            .chain(TAG.find(&clean))
            .map(|t| t.start())
            .min()
            .unwrap_or(clean.len())
    });
    let title = clean[..end]
        .replace(['(', ')'], " ")
        .trim_matches(trim)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let suffix = &clean[year.map(|y| y.end()).unwrap_or(0)..];
    if EP.is_match(&clean) || EXTRA.is_match(suffix) || norm(&title).is_empty() || title.len() > 160
    {
        return (local_id.into(), quality, None);
    }
    let y = year.map(|m| m.as_str()).unwrap_or("");
    let key = if !y.is_empty() || !quality.is_empty() {
        id(&format!("movie\0{}\0{}", norm(&title), y))
    } else {
        local_id.into()
    };
    (key, quality, Some((title, y.into())))
}

static PAIR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?:^|[\s.\[_-])",
        r"(?:s(?:eason)?[ ._-]*(\d{1,3})[ ._-]*e(?:pisode)?[ ._-]*(\d{1,4})",
        r"|(\d{1,2})x(\d{1,3}))(?:\s*(e|-e?)(\d{1,3}))?(?:$|[^\d])",
    ))
    .unwrap()
});
static SEASON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:season|s)[ ._-]*(\d{1,3})\b").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:e(?:p(?:isode)?)?[ ._-]*)?(\d{1,3})(?:$|[ ._-])").unwrap()
});
type TvTitle = (String, String, Vec<(u32, u32)>);
pub(super) fn tv_title(stem: &str, path: &Path) -> Option<TvTitle> {
    let stem = stem
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .map(|(_, s)| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(stem);
    let parent = path.parent()?;
    let folder = parent.file_name()?.to_str()?;
    let season_folder = SEASON.captures(folder);
    let from_folder = || {
        if season_folder.is_some() || folder.eq_ignore_ascii_case("specials") {
            parent.parent()?.file_name()?.to_str()
        } else {
            Some(folder)
        }
    };
    let (raw, season, num, end) = if let Some(m) = PAIR.captures(stem) {
        let prefix = stem[..m.get(0)?.start()].trim_matches([' ', '.', '-', '_', '[', ']']);
        let raw = if prefix.is_empty() {
            from_folder()?
        } else {
            prefix
        };
        let season = m.get(1).or(m.get(3))?.as_str().parse::<u32>().ok()?;
        let ep = m.get(2).or(m.get(4))?.as_str().parse::<u32>().ok()?;
        let end = m
            .get(6)
            .and_then(|s| s.as_str().parse().ok())
            .filter(|&n| n > ep && n <= ep + 20)
            .unwrap_or(ep);
        (raw, season, ep, end)
    } else {
        let season = if folder.eq_ignore_ascii_case("specials") {
            0
        } else {
            season_folder.as_ref()?[1].parse().ok()?
        };
        let num = NUMBER.captures(stem)?[1].parse().ok()?;
        (from_folder()?, season, num, num)
    };
    let title = raw.replace(['.', '_'], " ");
    let year = YEAR.find_iter(&title).find(|m| {
        !title[..m.start()].trim_matches([' ', '(', '[']).is_empty()
            && title[m.end()..]
                .trim_matches([' ', ')', ']', '-'])
                .is_empty()
    });
    let name = title[..year.map_or(title.len(), |m| m.start())]
        .trim_matches([' ', '-', '(', '[', ')', ']'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if norm(&name).is_empty() || name.len() > 160 {
        return None;
    }
    Some((
        name,
        year.map_or("", |m| m.as_str()).into(),
        (num..=end).map(|e| (season, e)).collect(),
    ))
}

pub(super) fn edition(stem: &str) -> (String, String) {
    static CUT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\{edition-([^}]{1,60})\}|\b(director'?s[ ._-]+cut|extended(?:[ ._-]+(?:cut|edition))?|theatrical(?:[ ._-]+cut)?|final[ ._-]+cut|unrated|special[ ._-]+edition)\b").unwrap()
    });
    static BONUS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(trailer|bonus|deleted[ ._-]+scenes?|featurette|extras?|sample)\b")
            .unwrap()
    });
    let standard = stem.replace('_', " ");
    if let Some(hit) = BONUS.find(&standard) {
        return (stem.into(), hit.as_str().replace(['.', '_'], " "));
    }
    if let Some(hit) = CUT.captures(&standard) {
        let name = hit
            .get(1)
            .or_else(|| hit.get(2))
            .unwrap()
            .as_str()
            .replace(['.', '_'], " ");
        return (CUT.replace(&standard, " ").into_owned(), name);
    }
    (stem.into(), String::new())
}

// Absolute numbering is opt-in. Episode counts are supplied per anime folder.
pub(super) fn absolute(stem: &str, path: &Path, src: &crate::config::Source) -> Option<TvTitle> {
    if !matches!(src.kind.as_str(), "anime" | "shows") {
        return None;
    }
    static ABS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:\[[^\]]+\]\s*)?(?:(.+?)\s+-\s+)?(?:ep?\.?\s*)?(\d{1,4})(?:v\d+)?(?:$|[ ._\[-])").unwrap()
    });
    let hit = ABS.captures(stem)?;
    let mut ep: u32 = hit[2].parse().ok()?;
    if ep == 0 {
        return None;
    }
    let title = hit
        .get(1)
        .map(|v| v.as_str())
        .unwrap_or(path.parent()?.file_name()?.to_str()?)
        .replace(['.', '_'], " ");
    let mut season = 1;
    for &n in &src.seasons {
        if ep <= n {
            break;
        }
        ep -= n;
        season += 1;
    }
    Some((title, String::new(), vec![(season, ep)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups() {
        let a = identify("Avengers.Doomsday.2026.1080p.DCPRIP.x264-DKS.Final", "f1");
        let b = identify("Avengers.Doomsday.2026.2160p.HEVC.AC3", "f2");
        assert_eq!(a.0, b.0);
        assert_eq!(
            identify("[Group] (Title) Subtitle - Part Name (2025) 1080p", "a")
                .2
                .unwrap()
                .0,
            "Title Subtitle - Part Name"
        );
        assert_eq!(a.1, "1080p");
        assert_eq!(b.1, "2160p");
        assert_eq!(a.2, Some(("Avengers Doomsday".into(), "2026".into())));
        assert_ne!(identify("Dune 1984", "a").0, identify("Dune 2021", "b").0);
        assert!(identify("Dune 2021 Trailer", "a").2.is_none());
        assert!(identify("Show.S02E08", "a").2.is_none());
        assert_eq!(
            identify("2001.A.Space.Odyssey.1968", "a").2.unwrap().0,
            "2001 A Space Odyssey"
        );
    }
}
