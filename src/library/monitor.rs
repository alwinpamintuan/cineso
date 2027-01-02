use crate::{
    config::{self, Settings},
    library::{self, Shared, catalog},
    media::{artwork, inspection, tool_path},
};
use anyhow::Result;
use notify::{RecursiveMode, Watcher};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Default, serde::Serialize)]
pub struct Progress {
    pub watching: bool,
    pub busy: bool,
    pub probe: bool,
    pub ffmpeg: bool,
    pub pending: usize,
    pub warning: String,
    pub valid: bool,
}

pub struct Monitor {
    pub refresh: SyncSender<()>,
    stop: Arc<AtomicBool>,
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.refresh.try_send(());
    }
}

impl Monitor {
    pub fn start(
        s: Settings,
        lib: Shared,
        root: PathBuf,
        report: impl Fn(Progress) + Send + 'static,
    ) -> Monitor {
        let (tx, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let monitor = Self {
            refresh: tx.clone(),
            stop: stop.clone(),
        };
        thread::spawn(move || {
            let mut watches = std::collections::HashMap::new();
            let mut progress = Progress::default();
            let client = catalog::client().ok();
            let db = config::open(&config::profile(&root)).ok();
            let legacy = root.join("NuvioShare/artwork");
            let dir = config::profile(&root);
            let cache = dir.join("artwork");
            let mut inventory = super::scan::Inventory::default();
            let paths = s.folders().cloned().collect::<Vec<_>>();
            let dirty = Arc::new(std::sync::Mutex::new(Vec::<PathBuf>::new()));
            let mut full = Instant::now();
            while !stop.load(Ordering::Acquire) {
                progress.ffmpeg = tool_path("ffmpeg.exe").is_some();
                for folder in s.folders() {
                    if watches.contains_key(folder) {
                        continue;
                    }
                    let events = tx.clone();
                    let changes = dirty.clone();
                    if let Ok(mut w) =
                        notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
                            if !matches!(ev,Ok(ref e) if e.kind.is_access()) {
                                let mut pending = changes.lock().unwrap();
                                if let Ok(event) = ev
                                    && !event.paths.is_empty()
                                    && pending.len() < 256
                                {
                                    pending.extend(event.paths);
                                } else {
                                    pending.push(PathBuf::new());
                                }
                                let _ = events.try_send(());
                            }
                        })
                        && w.watch(std::path::Path::new(folder), RecursiveMode::Recursive)
                            .is_ok()
                    {
                        watches.insert(folder.clone(), w);
                    }
                }
                progress.busy = true;
                progress.watching = watches.len() == s.folders().count();
                report(progress.clone());
                let mut run = || -> Result<()> {
                    let mut changes = std::mem::take(&mut *dirty.lock().unwrap());
                    if full.elapsed() > Duration::from_secs(120)
                        || changes.iter().any(|p| {
                            !p.is_absolute() || !paths.iter().any(|root| p.starts_with(root))
                        })
                    {
                        changes.clear();
                    }
                    if changes.is_empty() {
                        full = Instant::now();
                    }
                    if let Ok(private) = std::fs::canonicalize(&dir) {
                        let protected = PathBuf::from(private.to_string_lossy().to_lowercase());
                        for p in &paths {
                            if let Ok(root) = library::root(p) {
                                anyhow::ensure!(
                                    !PathBuf::from(root.to_string_lossy().to_lowercase())
                                        .starts_with(&protected),
                                    "Choose media outside the Cineso profile."
                                );
                            }
                        }
                    }
                    let mut index = inventory.scan(&paths, &s.sources, &changes)?;
                    let db_ref = db.as_ref().ok_or_else(|| {
                        anyhow::anyhow!("Cannot open the local library database.")
                    })?;
                    let publish = |raw: &library::Library| -> Result<()> {
                        if !stop.load(Ordering::Acquire) {
                            let snapshot =
                                super::personal::snapshot(raw.clone(), &s, db_ref, &dir)?;
                            *lib.write().unwrap() = Arc::new(snapshot);
                        }
                        Ok(())
                    };
                    let mut pending = Vec::new();
                    let mut probes = Vec::new();
                    let exe = inspection::probe_path();
                    progress.probe = exe.is_some();
                    if let Some(db) = &db {
                        inspection::init(db)?;
                        let tx = db.unchecked_transaction()?;
                        for (i, movie) in index.movies.iter_mut().enumerate() {
                            for (j, file) in movie.versions.iter_mut().enumerate() {
                                if inspection::restore(&tx, file)? && exe.is_some() {
                                    probes.push((i, j))
                                }
                            }
                        }
                        tx.commit()?;
                    }
                    progress.pending = probes.len();
                    if probes.is_empty() {
                        for m in &mut index.movies {
                            inspection::sort(m)
                        }
                    }

                    if s.online
                        && let Some(db) = &db
                    {
                        for (i, movie) in index.movies.iter_mut().enumerate() {
                            if !movie.meta["personal"].is_string()
                                && catalog::restore(db, &legacy, movie)?
                            {
                                pending.push(i);
                            }
                        }
                    }
                    let mut art_jobs = false;
                    for m in &mut index.movies {
                        if (m.meta["personal"].is_string() && progress.ffmpeg)
                            || (s.online && !m.meta["personal"].is_string())
                        {
                            art_jobs |= artwork::cache(&cache, m, None, false)?;
                        }
                    }
                    progress.valid = true;
                    progress.warning = if !index.unavailable.is_empty() {
                        for folder in &index.unavailable {
                            watches.remove(folder);
                        }
                        progress.watching = false;
                        format!("Folder unavailable: {}", index.unavailable.join(", "))
                    } else if index.skipped > 0 {
                        format!("Skipped {} inaccessible entries.", index.skipped)
                    } else {
                        String::new()
                    };
                    publish(&index)?;
                    progress.busy = art_jobs || !pending.is_empty() || !probes.is_empty();
                    report(progress.clone());
                    if let (Some(exe), Some(db)) = (&exe, &db) {
                        let mut last = Instant::now();
                        for (i, j) in probes {
                            if stop.load(Ordering::Acquire) {
                                return Ok(());
                            }
                            inspection::update(db, exe, &mut index.movies[i].versions[j])?;
                            progress.pending -= 1;
                            if last.elapsed() > Duration::from_secs(2) {
                                publish(&index)?;
                                report(progress.clone());
                                last = Instant::now();
                            }
                            if rx.try_recv().is_ok() {
                                let _ = tx.try_send(());
                                break;
                            }
                        }
                        for m in &mut index.movies {
                            inspection::sort(m)
                        }
                        publish(&index)?;
                    }
                    if s.online {
                        if let (Some(client), Some(db)) = (&client, &db) {
                            let mut last = Instant::now();
                            for i in pending {
                                if stop.load(Ordering::Acquire) {
                                    return Ok(());
                                }
                                if catalog::update(db, client, &mut index.movies[i]).is_err() {
                                    progress.warning =
                                        "Catalog unavailable. Showing saved matches and filenames."
                                            .into();
                                    break;
                                }
                                if last.elapsed() > Duration::from_secs(2) {
                                    publish(&index)?;
                                    report(progress.clone());
                                    last = Instant::now();
                                }
                                if rx.try_recv().is_ok() {
                                    let _ = tx.try_send(());
                                    break;
                                }
                                thread::sleep(Duration::from_millis(180));
                            }
                        } else {
                            progress.warning =
                                "Title matching is unavailable. Check the local cache and network."
                                    .into()
                        }
                    }
                    let mut last = Instant::now();
                    let mut misses = 0;
                    for m in 0..index.movies.len() {
                        if stop.load(Ordering::Acquire) {
                            return Ok(());
                        }
                        if rx.try_recv().is_ok() {
                            let _ = tx.try_send(());
                            break;
                        }
                        let private = index.movies[m].meta["personal"].is_string();
                        if (private && !progress.ffmpeg) || (!private && (!s.online || misses >= 2))
                        {
                            continue;
                        }
                        if artwork::cache(&cache, &mut index.movies[m], client.as_ref(), true)
                            .is_err()
                        {
                            if !private {
                                misses += 1;
                            }
                            if progress.warning.is_empty() {
                                progress.warning="Some artwork is unavailable. You can choose covers in the library.".into();
                            }
                        }
                        if last.elapsed() > Duration::from_secs(3) {
                            publish(&index)?;
                            report(progress.clone());
                            last = Instant::now();
                        }
                    }
                    publish(&index)?;
                    Ok(())
                };
                if let Err(e) = run() {
                    progress.valid = false;
                    progress.warning = e.to_string();
                    watches.clear();
                    progress.watching = false;
                    *lib.write().unwrap() = Arc::default();
                }
                progress.busy = false;
                report(progress.clone());
                if !wait(&rx, &stop, progress.watching) {
                    break;
                }
            }
        });
        monitor
    }
}

fn wait(rx: &Receiver<()>, stop: &AtomicBool, watching: bool) -> bool {
    if stop.load(Ordering::Acquire) {
        return false;
    }
    match rx.recv_timeout(Duration::from_secs(if watching { 120 } else { 20 })) {
        Err(RecvTimeoutError::Disconnected) => false,
        Err(RecvTimeoutError::Timeout) => true,
        Ok(_) => {
            thread::sleep(Duration::from_millis(450));
            while rx.try_recv().is_ok() {}
            true
        }
    }
}
