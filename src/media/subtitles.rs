use crate::library::{Movie, digest};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use tokio::io::AsyncReadExt;
#[derive(Clone, Serialize, Debug)]
pub struct Sidecar {
    pub id: String,
    pub lang: String,
    pub label: String,
    pub ext: String,
    #[serde(skip)]
    pub path: PathBuf,
}

pub fn mime(ext: &str) -> Option<&'static str> {
    match ext {
        "srt" => Some("application/x-subrip"),
        "ass" | "ssa" => Some("text/x-ssa"),
        "vtt" => Some("text/vtt"),
        _ => None,
    }
}

pub(crate) fn language(part: &str) -> Option<&str> {
    Some(match part {
        "en" | "english" => "eng",
        "ja" | "jp" | "japanese" => "jpn",
        "zh" | "chi" | "chinese" => "zho",
        "ko" | "korean" => "kor",
        "tl" | "tagalog" => "tgl",
        "filipino" => "fil",
        "fr" | "fre" | "french" => "fra",
        "de" | "ger" | "german" => "deu",
        "it" | "italian" => "ita",
        "es" | "spanish" => "spa",
        "pt" | "portuguese" => "por",
        "ru" | "russian" => "rus",
        "ar" | "arabic" => "ara",
        "th" | "thai" => "tha",
        "hi" | "hindi" => "hin",
        "vi" | "vietnamese" => "vie",
        "id" | "indonesian" => "ind",
        "nl" | "dutch" => "nld",
        "sv" | "swedish" => "swe",
        "pl" | "polish" => "pol",
        "sdh" | "cc" | "hires" | "forced" | "default" => return None,
        s if (s.len() == 3 || s.len() == 2) && s.bytes().all(|b| b.is_ascii_alphabetic()) => s,
        _ => return None,
    })
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

pub fn assign(titles: &mut [Movie], files: Vec<PathBuf>) {
    let mut folders: HashMap<PathBuf, Vec<(String, usize, usize)>> = HashMap::new();
    for (i, title) in titles.iter().enumerate() {
        for (j, v) in title.versions.iter().enumerate() {
            if let Some(dir) = v.path.parent() {
                folders
                    .entry(dir.into())
                    .or_default()
                    .push((stem(&v.path), i, j))
            }
        }
    }
    for path in files {
        let Some(dir) = path.parent() else { continue };
        let Some(ext) = path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_lowercase)
        else {
            continue;
        };
        let extra = matches!(
            dir.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .as_str(),
            "subs" | "subtitles"
        );
        let name = stem(&path);
        let best = std::iter::once(dir)
            .chain(dir.parent().filter(|_| extra))
            .filter_map(|d| folders.get(d))
            .flatten()
            .filter(|(s, _, _)| {
                name == *s
                    || name
                        .strip_prefix(s)
                        .is_some_and(|part| part.starts_with(['.', ' ', '-', '_', '[', '(']))
            })
            .max_by_key(|(s, _, _)| s.len());
        // A language-only file in Subs is unambiguous for one video.
        let simple = extra
            && name
                .split(['.', '-', '_', ' '])
                .next()
                .and_then(language)
                .is_some();
        let fallback = dir
            .parent()
            .and_then(|p| folders.get(p))
            .filter(|items| simple && items.len() == 1)
            .map(|items| &items[0]);
        let Some((base, i, j)) = best.or(fallback) else {
            continue;
        };
        let v = &mut titles[*i].versions[*j];
        if !path.starts_with(&v.root) {
            continue;
        }
        let parts = name[if best.is_none() { 0 } else { base.len() }..]
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let lang = parts
            .iter()
            .find_map(|s| language(s))
            .unwrap_or("und")
            .to_owned();
        let mut label = if lang == "und" {
            "External".into()
        } else {
            lang.to_uppercase()
        };
        if parts.contains(&"forced") {
            label.push_str(" forced")
        }
        if parts.contains(&"sdh") || parts.contains(&"cc") {
            label.push_str(" SDH")
        }
        label.push_str(&format!(" ({})", ext.to_uppercase()));
        let id = format!("sub_{}", &digest(&path.to_string_lossy())[..24]);
        v.subtitles.push(Sidecar {
            id,
            lang,
            label,
            ext,
            path,
        });
    }
    for title in titles {
        for v in &mut title.versions {
            v.subtitles.sort_by(|a, b| a.path.cmp(&b.path))
        }
    }
}

pub async fn load(s: &Sidecar, root: &Path) -> Option<Vec<u8>> {
    const LIMIT: u64 = 16 * 1024 * 1024;
    let actual = tokio::fs::canonicalize(&s.path).await.ok()?;
    if actual != s.path || !actual.starts_with(root) {
        return None;
    }
    let f = tokio::fs::File::open(actual).await.ok()?;
    let mut buf = Vec::new();
    f.take(LIMIT + 1).read_to_end(&mut buf).await.ok()?;
    if buf.len() > LIMIT as usize {
        return None;
    }
    if buf.starts_with(&[0xff, 0xfe]) || buf.starts_with(&[0xfe, 0xff]) {
        let units = buf[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| {
                if buf[0] == 0xff {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                }
            })
            .collect::<Vec<_>>();
        return Some(String::from_utf16_lossy(&units).into_bytes());
    }
    Some(buf)
}
