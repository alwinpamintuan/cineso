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
    let paths = folders.cloned().collect::<Vec<_>>();
    Inventory::default().scan(&paths, &Default::default(), &[])
}

#[derive(Default)]
struct Files {
    root: PathBuf,
    videos: HashMap<PathBuf, Movie>,
    captions: std::collections::HashSet<PathBuf>,
    skipped: usize,
}
#[derive(Default)]
pub(super) struct Inventory(HashMap<String, Files>);
impl Inventory {
    pub fn scan(
        &mut self,
        paths: &[String],
        sources: &crate::config::Sources,
        changes: &[PathBuf],
    ) -> Result<Library> {
        let mut groups: HashMap<String, Movie> = HashMap::new();
        let mut captions = Vec::new();
        let mut skipped = 0;
        let mut unavailable = Vec::new();
        let mut readable = false;
        let mut roots = Vec::new();
        for (idx, folder) in paths.iter().enumerate() {
            let Ok(root) = root(folder) else {
                self.0.remove(folder);
                unavailable.push(folder.clone());
                continue;
            };
            if fs::read_dir(&root).is_err() {
                unavailable.push(folder.clone());
                continue;
            }
            let folded = PathBuf::from(root.to_string_lossy().to_lowercase());
            ensure!(
                !roots
                    .iter()
                    .any(|other: &PathBuf| other.starts_with(&folded) || folded.starts_with(other)),
                "Folders overlap. Choose separate library roots."
            );
            roots.push(folded);
            readable = true;
            let src = sources.get(folder).cloned().unwrap_or_default();
            let files = self.0.entry(folder.clone()).or_default();
            let folder = ScanRoot {
                root,
                source: folder,
                primary: idx == 0,
                config: src,
            };
            // Watcher paths are relative to the configured spelling. Rescan only
            // affected files or directory subtrees. A periodic walk repairs missed events.
            let mut dirty = Vec::new();
            if changes.is_empty() || files.root != folder.root {
                files.root = folder.root.clone();
                dirty.push(folder.root.clone());
            } else {
                for path in changes {
                    if let Ok(rel) = path
                        .strip_prefix(folder.source)
                        .or_else(|_| path.strip_prefix(&folder.root))
                    {
                        if rel
                            .components()
                            .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
                        {
                            continue;
                        }
                        let changed = folder.root.join(rel);
                        // Deleted paths just evict the old file or subtree. No need to walk siblings.
                        dirty.push(changed);
                    }
                }
            }
            dirty.sort();
            let mut prior: Option<PathBuf> = None;
            for base in dirty {
                if prior.as_ref().is_some_and(|p| base.starts_with(p)) {
                    continue;
                }
                prior = Some(base.clone());
                files.videos.retain(|p, _| !p.starts_with(&base));
                files.captions.retain(|p| !p.starts_with(&base));
                if base == folder.root {
                    files.skipped = 0;
                }
                if !base.starts_with(&folder.root)
                    || fs::canonicalize(&base).ok().as_ref() != Some(&base)
                {
                    continue;
                }
                if base != folder.root
                    && fs::symlink_metadata(&base).is_ok_and(|m| m.file_attributes() & 0x400 != 0)
                {
                    continue;
                }
                let iter = WalkDir::new(&base)
                    .follow_root_links(false)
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
                        Err(err) if err.depth() == 0 && base == folder.root => {
                            return Err(err.into());
                        }
                        Err(_) => {
                            files.skipped += 1;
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
                        files.captions.insert(p.to_path_buf());
                        continue;
                    }
                    if mime(&ext).is_none() {
                        continue;
                    }
                    let Ok(md) = e.metadata() else {
                        files.skipped += 1;
                        continue;
                    };
                    let mut item = HashMap::new();
                    folder.add_video(&mut item, &e, ext, md)?;
                    if let Some(movie) = item.into_values().next() {
                        files.videos.insert(p.to_owned(), movie);
                    }
                }
            }
            skipped += files.skipped;
            captions.extend(files.captions.iter().cloned());
            for item in files.videos.values() {
                if let Some(movie) = groups.get_mut(&item.id) {
                    movie.versions.extend(item.versions.clone());
                } else {
                    groups.insert(item.id.clone(), item.clone());
                }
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
            ..Default::default()
        })
    }
}

struct ScanRoot<'a> {
    root: PathBuf,
    source: &'a str,
    primary: bool,
    config: crate::config::Source,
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
        let fid = if self.config.personal() {
            format!(
                "cp_{}",
                &super::digest(&format!("{}\0{rel}", self.root.display()))[..28]
            )
        } else if self.primary {
            id(&rel)
        } else {
            id(&format!("{}\0{rel}", self.root.display()))
        };
        let stem = p.file_stem().unwrap_or_default().to_string_lossy();
        let (clean, mut edition) = super::naming::edition(&stem);
        let bonus = rel.split('/').any(|name| {
            matches!(
                name.to_lowercase().as_str(),
                "extras" | "bonus" | "trailers" | "featurettes" | "deleted scenes"
            )
        });
        let (mut gid, quality, mut query) = identify(&clean, &fid);
        let mut episodes = Vec::new();
        if self.config.personal() {
            gid = fid.clone();
            query = None;
        } else if bonus {
            gid = fid.clone();
            query = None;
            if edition.is_empty() {
                edition = "Bonus feature".into();
            }
        } else if self.config.kind != "movies"
            && let Some((name, year, eps)) =
                tv_title(&stem, p).or_else(|| super::naming::absolute(&stem, p, &self.config))
        {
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
        if self.config.personal() {
            movie.meta["personal"] = json!(self.config.kind);
            movie.meta["posterShape"] = json!("landscape");
            movie.meta["description"] = json!("");
        }
        movie.versions.push(Video {
            private_history: self.config.personal().then_some(self.config.history),
            edition: if self.config.personal() {
                String::new()
            } else {
                edition
            },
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notification_refreshes_only_the_changed_entry() {
        let root = std::env::temp_dir().join(crate::config::token());
        fs::create_dir(&root).unwrap();
        let paths = vec![root.to_string_lossy().to_string()];
        let sources = crate::config::Sources::default();
        let mut inventory = Inventory::default();
        let first = root.join("One.2020.mp4");
        let second = root.join("Two.2020.mp4");
        fs::write(&first, b"a").unwrap();
        fs::write(&second, b"b").unwrap();
        assert_eq!(
            inventory.scan(&paths, &sources, &[]).unwrap().movies.len(),
            2
        );
        fs::write(&first, b"longer").unwrap();
        fs::remove_file(&second).unwrap();
        let changed = inventory
            .scan(&paths, &sources, std::slice::from_ref(&first))
            .unwrap();
        assert_eq!(changed.movies.len(), 2);
        assert_eq!(changed.movies[0].versions[0].size, 6);
        assert_eq!(
            inventory
                .scan(&paths, &sources, &[second])
                .unwrap()
                .movies
                .len(),
            1
        );
        fs::remove_file(first).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
