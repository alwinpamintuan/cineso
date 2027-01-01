use super::{
    Library, Movie, Video, mime,
    naming::{id, identify, tv_title},
    norm, rank,
};
use crate::media::subtitles;
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    collections::HashMap,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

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
        let folder = ScanRoot {
            root,
            source: folder,
            primary: idx == 0,
        };
        let iter = WalkDir::new(&folder.root)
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
            if subtitles::mime(&ext).is_some() {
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
            folder.add_video(&mut groups, &e, ext, md)?;
        }
    }
    ensure!(
        readable,
        "No media folders are available. Check folder access in File Explorer."
    );
    merge_undated_seasons(&mut groups);
    let mut movies: Vec<_> = groups.into_values().collect();
    for m in &mut movies {
        m.versions.sort_by_key(|v| (-rank(v), v.name.clone()));
    }
    subtitles::assign(&mut movies, captions);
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

struct ScanRoot<'a> {
    root: PathBuf,
    source: &'a str,
    primary: bool,
}

impl ScanRoot<'_> {
    fn add_video(
        &self,
        groups: &mut HashMap<String, Movie>,
        e: &walkdir::DirEntry,
        ext: String,
        md: fs::Metadata,
    ) -> Result<()> {
        let p = e.path();
        // Preserve relative-path IDs for the original folder across upgrades.
        let rel = p
            .strip_prefix(&self.root)?
            .to_string_lossy()
            .replace('\\', "/");
        let fid = if self.primary {
            id(&rel)
        } else {
            id(&format!("{}\0{rel}", self.root.display()))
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
            let (title, year) = query
                .clone()
                .unwrap_or_else(|| (stem.replace(['.', '_'], " "), String::new()));
            let mut meta = json!({
                "id": gid,
                "name": title,
                "type": kind,
                "posterShape": "poster",
                "description": title
            });
            if !year.is_empty() {
                meta["releaseInfo"] = json!(year);
            }
            Movie {
                id: gid,
                meta,
                versions: vec![],
                query,
                ids: vec![],
                manual: false,
                episode_info: vec![],
            }
        });
        let modified = md
            .modified()
            .ok()
            .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
            .unwrap_or_default();
        movie.versions.push(Video {
            id: fid,
            name: e.file_name().to_string_lossy().into_owned(),
            quality,
            size: md.len(),
            media: None,
            subtitles: Vec::new(),
            added: 0,
            failed: false,
            stamp: modified.as_nanos(),
            ext,
            path: p.into(),
            root: self.root.clone(),
            source: self.source.to_owned(),
            episodes,
            modified: modified.as_secs(),
        });
        Ok(())
    }
}

fn merge_undated_seasons(groups: &mut HashMap<String, Movie>) {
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
}
