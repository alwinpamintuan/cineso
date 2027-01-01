use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, RwLock},
};
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

pub type Shared = Arc<RwLock<Arc<Library>>>;
#[derive(Default, Clone)]
pub struct Library {
    pub unavailable: Vec<String>,
    pub movies: Vec<Movie>,
    pub skipped: usize,
}
#[derive(Clone, Serialize)]
pub struct Movie {
    pub id: String,
    pub meta: Value,
    pub versions: Vec<Video>,
    #[serde(skip)]
    pub query: Option<(String, String)>,
    pub ids: Vec<String>,
    pub manual: bool,
    #[serde(skip)]
    pub episode_info: Vec<Value>,
}
#[derive(Clone, Serialize)]
pub struct Video {
    pub id: String,
    pub name: String,
    pub quality: String,
    pub size: u64,
    pub media: Option<crate::inspection::Media>,
    pub subtitles: Vec<crate::subtitles::Sidecar>,
    pub added: u64,
    pub failed: bool,
    #[serde(skip)]
    pub stamp: u128,
    pub ext: String,
    #[serde(skip)]
    pub path: PathBuf,
    #[serde(skip)]
    pub root: PathBuf,
    pub source: String,
    pub modified: u64,
    pub episodes: Vec<(u32, u32)>,
}
pub fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn id(s: &str) -> String {
    format!("ns_{}", &digest(s)[..24])
}
pub fn norm(s: &str) -> String {
    s.nfkd()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
pub fn mime(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "mkv" => "video/x-matroska",
        "mp4" | "m4v" => "video/mp4",
        "avi" => "video/x-msvideo",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "ts" | "m2ts" => "video/mp2t",
        "mpg" | "mpeg" => "video/mpeg",
        _ => return None,
    })
}
pub fn root(folder: &str) -> Result<PathBuf> {
    ensure!(!folder.is_empty(), "Choose a media folder first.");
    ensure!(
        Path::new(folder).is_absolute(),
        "Enter a full folder path or Windows share."
    );
    let path = fs::canonicalize(folder)
        .context("Can't open the folder. Check its path and access in File Explorer.")?;
    ensure!(
        path.is_dir()
            && (path.parent().is_some() || path.to_string_lossy().starts_with(r"\\?\UNC\")),
        "Choose a media folder, not a whole drive."
    );
    Ok(path)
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
        r"(?i)\b(trailer|sample|featurette|extras?|deleted scenes?|(cd|disc|disk|part) *\d+)\b",
    )
    .unwrap()
});

fn identify(stem: &str, local_id: &str) -> (String, String, Option<(String, String)>) {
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
pub fn rank(video: &Video) -> i32 {
    match video.quality.as_str() {
        "8k" | "8K" => 7680,
        "2160p" | "4k" => 2160,
        "1080p" => 1080,
        "1080i" => 1079,
        "720p" => 720,
        "480p" => 480,
        _ => video.media.as_ref().map_or(0, |m| m.height as i32),
    }
}

static PAIR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)(?:^|[\s.\[_-])(?:s(?:eason)?[ ._-]*(\d{1,3})[ ._-]*e(?:pisode)?[ ._-]*(\d{1,4})|(\d{1,2})x(\d{1,3}))(?:\s*(e|-e?)(\d{1,3}))?(?:$|[^\d])"
).unwrap()
});
static SEASON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:season|s)[ ._-]*(\d{1,3})\b").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:e(?:p(?:isode)?)?[ ._-]*)?(\d{1,3})(?:$|[ ._-])").unwrap()
});
type TvTitle = (String, String, Vec<(u32, u32)>);
fn tv_title(stem: &str, path: &Path) -> Option<TvTitle> {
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
impl Movie {
    pub fn kind(&self) -> &'static str {
        if self.meta["type"] == "series" {
            "series"
        } else {
            "movie"
        }
    }
    pub fn episodes(&self) -> Vec<Value> {
        use std::collections::{BTreeSet, HashMap};
        let info: HashMap<_, _> = self
            .episode_info
            .iter()
            .filter_map(|v| {
                Some((
                    (v["season"].as_u64()? as u32, v["episode"].as_u64()? as u32),
                    v,
                ))
            })
            .collect();
        let local: BTreeSet<_> = self
            .versions
            .iter()
            .flat_map(|v| v.episodes.iter().copied())
            .collect();
        local.into_iter().map(|(season,episode)|{
            let mut entry=json!({"id":format!("{}:{season}:{episode}",self.id),"season":season,"episode":episode,"title":format!("Episode {episode}"),"available":true});
            if let Some(item)=info.get(&(season,episode)){
                for field in ["title","released","thumbnail","overview","runtime","rating","seasonPoster"]{
                    if item[field].is_string(){entry[field]=item[field].clone()}
                }
            }
            entry
        }).collect()
    }
    pub fn detail(&self) -> Value {
        let mut meta = self.meta.clone();
        if self.kind() == "series" {
            meta["videos"] = json!(self.episodes());
        }
        meta
    }
}
#[cfg(test)]
pub fn scan(folder: &str) -> Result<Library> {
    scan_all(std::iter::once(&folder.to_string()))
}
pub fn scan_all<'a>(folders: impl Iterator<Item = &'a String>) -> Result<Library> {
    let mut groups: HashMap<String, Movie> = HashMap::new();
    let mut captions = Vec::new();
    let mut skipped = 0;
    let mut unavailable = Vec::new();
    let mut readable = false;
    for (idx, folder) in folders.enumerate() {
        let Ok(root) = root(folder) else {
            unavailable.push(folder.clone());
            continue;
        };
        if fs::read_dir(&root).is_err() {
            unavailable.push(folder.clone());
            continue;
        }
        readable = true;
        let iter = WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                e.depth() == 0
                    || (!e.file_name().to_string_lossy().starts_with('.')
                        && !e.path_is_symlink()
                        && e.path()
                            .symlink_metadata()
                            .is_ok_and(|m| m.file_attributes() & 0x400 == 0))
            });
        for entry in iter {
            let e = match entry {
                Ok(e) => e,
                Err(err) if err.depth() == 0 => return Err(err.into()),
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };
            if !e.file_type().is_file() {
                continue;
            }
            let p = e.path();
            let Some(ext) = p
                .extension()
                .and_then(|s| s.to_str())
                .map(str::to_lowercase)
            else {
                continue;
            };
            if crate::subtitles::mime(&ext).is_some() {
                captions.push(p.to_path_buf());
                continue;
            }
            if mime(&ext).is_none() {
                continue;
            }
            let Ok(md) = e.metadata() else {
                skipped += 1;
                continue;
            };
            let rel = p.strip_prefix(&root)?.to_string_lossy().replace('\\', "/");
            let fid = if idx == 0 {
                id(&rel)
            } else {
                id(&format!("{}\0{rel}", root.display()))
            };
            let stem = p.file_stem().unwrap_or_default().to_string_lossy();
            let (mut gid, quality, mut query) = identify(&stem, &fid);
            let mut episodes = Vec::new();
            if let Some((name, year, eps)) = tv_title(&stem, p) {
                gid = id(&format!("series\0{}\0{year}", norm(&name)));
                query = Some((name, year));
                episodes = eps;
            }
            let kind = if episodes.is_empty() {
                "movie"
            } else {
                "series"
            };
            let movie = groups.entry(gid.clone()).or_insert_with(|| {
            let (title, year) = query.clone().unwrap_or_else(|| (stem.replace(['.', '_'], " "), String::new()));
            let mut meta = json!({"id":gid,"name":title,"type":kind,"posterShape":"poster","description":title});
            if !year.is_empty() {
                meta["releaseInfo"] = json!(year);
            }
            Movie { id: gid, meta, versions: vec![], query, ids: vec![], manual: false,episode_info:vec![] }
        });
            movie.versions.push(Video {
                id: fid,
                name: e.file_name().to_string_lossy().into_owned(),
                quality,
                size: md.len(),
                media: None,
                subtitles: Vec::new(),
                added: 0,
                failed: false,
                stamp: md
                    .modified()
                    .ok()
                    .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos()),
                ext,
                path: p.into(),
                root: root.clone(),
                source: folder.clone(),
                episodes,
                modified: md
                    .modified()
                    .ok()
                    .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs()),
            });
        }
    }
    ensure!(
        readable,
        "No media folders are available. Check folder access in File Explorer."
    );
    // Resolve an undated season against a single dated edition, never across remakes.
    let mut dated: HashMap<String, Vec<String>> = HashMap::new();
    for group in groups.values().filter(|m| m.kind() == "series") {
        if let Some((name, year)) = &group.query
            && !year.is_empty()
        {
            dated.entry(norm(name)).or_default().push(group.id.clone());
        }
    }
    for (name, ids) in dated {
        if ids.len() == 1
            && let Some(other) = groups.remove(&id(&format!("series\0{name}\0")))
            && let Some(target) = groups.get_mut(&ids[0])
        {
            target.versions.extend(other.versions);
        }
    }
    let mut movies: Vec<_> = groups.into_values().collect();
    for m in &mut movies {
        m.versions.sort_by_key(|v| (-rank(v), v.name.clone()));
    }
    crate::subtitles::assign(&mut movies, captions);
    movies.sort_by_cached_key(|m| {
        (
            m.meta["name"].as_str().unwrap_or("").to_lowercase(),
            m.id.clone(),
        )
    });
    Ok(Library {
        unavailable,
        movies,
        skipped,
    })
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
