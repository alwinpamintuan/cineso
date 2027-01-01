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
    pub private: std::collections::BTreeMap<String, Library>,
    pub artwork: PathBuf,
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
    pub edition: String,
    #[serde(skip)]
    pub private_history: Option<bool>,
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

    /// Nuvio keys watch progress by title ID. Cached aliases can be in any order.
    /// Keep self.id stable for local matches, old links and the desktop library.
    pub fn catalog_id(&self) -> &str {
        self.ids
            .iter()
            .find(|id| id.starts_with("tt"))
            .or_else(|| self.ids.iter().find(|id| id.starts_with("tmdb:")))
            .map_or(&self.id, String::as_str)
    }

    pub(crate) fn matches_id(&self, id: &str) -> bool {
        self.id == id
            || self.ids.iter().any(|alias| alias == id)
            || self.versions.iter().any(|video| video.id == id)
    }

    pub(crate) fn preview(&self) -> Value {
        let mut meta = self.meta.clone();
        let id = self.catalog_id();
        meta["id"] = json!(id);
        if id.starts_with("tt") {
            meta["imdb_id"] = json!(id);
        }
        meta
    }

    pub fn episodes(&self) -> Vec<Value> {
        self.episodes_with(std::iter::empty())
    }

    fn episodes_with<'a>(&'a self, others: impl Iterator<Item = &'a Self>) -> Vec<Value> {
        use std::collections::{BTreeSet, HashMap};
        let id = self.catalog_id();
        let mut info = HashMap::new();
        let mut local = BTreeSet::new();
        // Separate filename groups can be matched to the same show.
        for show in std::iter::once(self).chain(others) {
            for video in &show.versions {
                local.extend(video.episodes.iter().copied());
            }
            for item in &show.episode_info {
                if let (Some(season), Some(episode)) =
                    (item["season"].as_u64(), item["episode"].as_u64())
                {
                    info.entry((season as u32, episode as u32)).or_insert(item);
                }
            }
        }
        local
            .into_iter()
            .map(|(season, episode)| {
                let mut entry = json!({
                    "id": format!("{id}:{season}:{episode}"),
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
        self.detail_with(std::iter::empty())
    }

    pub(crate) fn detail_with<'a>(&'a self, others: impl Iterator<Item = &'a Self>) -> Value {
        let mut meta = self.preview();
        if self.kind() == "series" {
            meta["videos"] = json!(self.episodes_with(others));
        }
        meta
    }
}
