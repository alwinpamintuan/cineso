use crate::{
    config::{self, Settings},
    library::{self, Shared, catalog},
    media::inspection,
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
            while !stop.load(Ordering::Acquire) {
                for folder in s.folders() {
                    if watches.contains_key(folder) {
                        continue;
                    }
                    let events = tx.clone();
                    if let Ok(mut w) =
                        notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
                            if !matches!(ev,Ok(ref e) if e.kind.is_access()) {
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
                    let mut index = library::scan_all(s.folders())?;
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
                            if catalog::restore(db, &legacy, movie)? {
                                pending.push(i);
                            }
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
                    *lib.write().unwrap() = Arc::new(index.clone());
                    progress.busy = !pending.is_empty() || !probes.is_empty();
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
                                *lib.write().unwrap() = Arc::new(index.clone());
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
                        *lib.write().unwrap() = Arc::new(index.clone());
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
                                    *lib.write().unwrap() = Arc::new(index.clone());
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
                    *lib.write().unwrap() = Arc::new(index);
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
