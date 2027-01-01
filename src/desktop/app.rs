//! State transitions for scanning, sharing, settings and update checks.
use super::{App, Msg, post};
use anyhow::{Context, Result, ensure};
use cineso::{
    config::{self, Settings},
    library::{self, monitor},
    server, updates,
};
use serde_json::Value;
use std::{path::PathBuf, sync::atomic::Ordering};

impl App {
    pub(super) fn check_updates(&mut self, manual: bool) {
        if self.update.busy || (!manual && (!self.s.auto_update || self.update.ready.is_some())) {
            return;
        }
        let dir = config::profile(&self.root);
        let repo = self.s.update_repo.clone();
        let proxy = self.proxy.clone();
        self.update = updates::Status {
            busy: true,
            message: "Checking GitHub Releases…".into(),
            ..Default::default()
        };
        std::thread::spawn(move || {
            let result = updates::check(&dir, &repo, manual, |text| {
                post(
                    &proxy,
                    Msg::Update(updates::Status {
                        busy: true,
                        message: text.into(),
                        ..Default::default()
                    }),
                )
            });
            post(
                &proxy,
                Msg::Update(result.unwrap_or_else(updates::Status::error)),
            );
        });
    }

    pub(super) fn scan(&mut self) {
        if let Some((_, flag)) = self.comparison.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.results.clear();
        self.serial += 1;
        self.data = Default::default();
        self.monitor = None;
        self.progress = Default::default();
        if !self.s.folder.is_empty() {
            self.progress.busy = true;
            let proxy = self.proxy.clone();
            let n = self.serial;
            self.monitor = Some(monitor::Monitor::start(
                self.s.clone(),
                self.data.clone(),
                self.root.clone(),
                move |state| post(&proxy, Msg::Progress(n, state)),
            ));
        }
    }

    pub(super) fn toggle(&mut self) -> Result<()> {
        self.auto = false;
        if self.server.is_some() {
            self.stop_sharing();
        } else {
            ensure!(
                self.progress.valid,
                "Choose an accessible media folder and wait for the scan to finish."
            );
            self.server = Some(server::Server::start(self.s.clone(), self.data.clone())?);
        }
        Ok(())
    }

    pub(super) fn change(&mut self, val: Value) -> Result<()> {
        let mut next: Settings =
            serde_json::from_value(val.clone()).context("Check the folder, address and port.")?;
        next.folder = next.folder.trim().trim_matches('"').into();
        for p in &mut next.extra {
            *p = p.trim().trim_matches('"').into();
        }
        let rotate = val["resetFolder"].as_str();
        next.grant(&self.s, rotate);
        let folder = next.sources != self.s.sources
            || next.links != self.s.links
            || next.folder != self.s.folder
            || next.extra != self.s.extra;
        next.key = if val["rotate"] == true {
            config::token()
        } else {
            self.s.key.clone()
        };
        next.update_repo = updates::repository(&next.update_repo)?;
        let update_changed =
            next.update_repo != self.s.update_repo || next.auto_update != self.s.auto_update;
        ensure!(
            !update_changed || !self.update.busy,
            "Wait for the update check to finish."
        );
        next.validate()?;
        if folder {
            ensure!(
                self.reel.is_none(),
                "Finish or cancel the current reel first."
            );
            ensure!(!next.folder.is_empty(), "Choose a media folder.");
            let mut roots = Vec::new();
            for f in next.folders() {
                let Ok(path) = library::root(f) else {
                    ensure!(
                        self.s.folders().any(|p| p == f),
                        "Cannot open {f}. Check access in File Explorer."
                    );
                    continue;
                };
                let folded = PathBuf::from(path.to_string_lossy().to_lowercase());
                ensure!(
                    !roots
                        .iter()
                        .any(|other: &PathBuf| folded.starts_with(other)
                            || other.starts_with(&folded)),
                    "Use distinct folders. Subfolders are already included."
                );
                roots.push(folded);
            }
        }
        ensure!(
            !next.auto_share || !next.folder.is_empty(),
            "Choose a media folder first."
        );
        let changed = folder || next.online != self.s.online;
        ensure!(
            self.server.is_none() || (!changed && next.base() == self.s.base()),
            "Stop sharing before changing the source or connection."
        );
        if next.startup != self.s.startup {
            config::startup(next.startup).context("Windows couldn't change the sign-in setting.")?
        }
        if let Err(e) = config::save(&self.db, &next) {
            if next.startup != self.s.startup {
                let _ = config::startup(self.s.startup);
            }
            return Err(e);
        }
        if let Some(server) = &self.server {
            server.set_rows(next.rows.clone());
            server.set_preference(next.preference);
            server.set_history(next.keep_history);
        }
        self.s = next;
        self.dashboard.power(self.s.prevent_sleep);
        if update_changed {
            self.update = updates::Status::default();
            self.check_updates(false);
        }
        self.auto = false;
        if changed {
            self.scan()
        }
        Ok(())
    }
}
