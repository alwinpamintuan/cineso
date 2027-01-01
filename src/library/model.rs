use crate::media::{inspection::Media, subtitles::Sidecar};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
};
use unicode_normalization::UnicodeNormalization;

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
    pub media: Option<Media>,
    pub subtitles: Vec<Sidecar>,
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
        local
            .into_iter()
            .map(|(season, episode)| {
                let mut entry = json!({
                    "id": format!("{}:{season}:{episode}",self.id),
                    "season": season,
                    "episode": episode,
                    "title": format!("Episode {episode}"),
                    "available": true
                });
                if let Some(item) = info.get(&(season, episode)) {
                    for field in [
                        "title",
                        "released",
                        "thumbnail",
                        "overview",
                        "runtime",
                        "rating",
                        "seasonPoster",
                    ] {
                        if item[field].is_string() {
                            entry[field] = item[field].clone();
                        }
                    }
                }
                entry
            })
            .collect()
    }

    pub fn detail(&self) -> Value {
        let mut meta = self.meta.clone();
        if self.kind() == "series" {
            meta["videos"] = json!(self.episodes());
        }
        meta
    }
}
