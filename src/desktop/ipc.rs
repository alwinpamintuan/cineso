//! WebView messages, including the public view of the current library.
use super::{App, Msg, post};
use anyhow::{Context, Result, ensure};
use cineso::{
    config,
    library::{self, catalog, collections, health},
    media::inspection,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wry::WebView;

impl App {
    pub(super) fn snapshot(&self) -> Value {
        let data = self.data.read().unwrap().clone();
        let movies = data
            .movies
            .iter()
            .map(|m| {
                let mut row = json!(m);
                row["catalogId"] = json!(m.catalog_id());
                if m.kind() == "series" {
                    row["meta"] = m.detail();
                    row["gaps"] = json!(health::gaps(m));
                    row["schedule"]=json!(m.episode_info.iter().map(|ep|json!({"season":ep["season"],"episode":ep["episode"],"released":ep["released"],"title":ep["title"],"seasonPoster":ep["seasonPoster"]})).collect::<Vec<_>>());
                }
                for (v, obj) in m
                    .versions
                    .iter()
                    .zip(row["versions"].as_array_mut().unwrap())
                {
                    let rules = health::RULES
                        .into_iter()
                        .filter(|rule| health::matches_rule(rule, m, v))
                        .collect::<Vec<_>>();
                    obj["rules"] = json!(rules);
                    obj["rank"] = json!(library::rank(v));
                }
                let mut order: Vec<_> = m.versions.iter().enumerate().collect();
                order.sort_by_key(|(_, v)| collections::priority(self.s.preference, v));
                let mut versions = row["versions"].take();
                row["versions"] =
                    Value::Array(order.into_iter().map(|(i, _)| versions[i].take()).collect());
                row
            })
            .collect::<Vec<_>>();
        json!({
            "rowMembers":self.s.rows.iter().filter(|r|!r.collection.mode.is_empty()).map(|r|{
                let ids=collections::preview(r,&data).into_iter().map(|m|&m.id).collect::<Vec<_>>();
                (r.id.clone(),json!(ids))
            }).collect::<serde_json::Map<String,Value>>(),
            "personal":data.private.values().flat_map(|lib|lib.movies.iter()).map(|m|{
                let mut row=json!(m);
                row["meta"]=m.detail();
                row
            }).collect::<Vec<_>>(),
            "rendering":self.reel.as_ref().map(|pair|&pair.0),
            "desktop": self.shell.prefs, "toolsBusy":self.tools_busy,
            "config":self.s.public(),"ips":self.ips,"progress":self.progress,"movies":movies,
            "candidates":health::candidates(&data),"comparison":self.comparison.as_ref().map(|c|&c.0),
            "results":self.results,"sharing":self.server.is_some(),"error":self.error,
            "version":env!("CARGO_PKG_VERSION"),"update":self.update,
            "live":self.dashboard.live,"names":self.dashboard.names,"history":self.dashboard.history,
            "awake":self.dashboard.awake,"powerError":self.dashboard.power_error
        })
    }

    pub(super) fn action(&mut self, msg: &Value, view: &Option<WebView>) -> Result<()> {
        match msg["action"].as_str().unwrap_or("") {
            "renameDevice" => {
                let ip = msg["value"]["ip"].as_str().context("Choose a device.")?;
                let name = msg["value"]["name"].as_str().context("Enter a name.")?;
                self.dashboard.rename(&self.db, ip, name)?;
                send(view, "toast", json!("Device name updated"));
            }
            "clearHistory" => {
                self.dashboard.clear(&self.db)?;
                send(view, "toast", json!("Streaming history cleared"));
            }
            "checkUpdates" => self.check_updates(true),
            "toggle" => self.toggle()?,
            "cancelCompare" => {
                if let Some((_, flag)) = &self.comparison {
                    flag.store(true, Ordering::Relaxed);
                }
            }
            "compare" => {
                ensure!(
                    self.comparison.is_none(),
                    "A comparison is already running."
                );
                let lib = self.data.read().unwrap().clone();
                let find = |k: usize| {
                    lib.movies
                        .iter()
                        .flat_map(|m| &m.versions)
                        .find(|v| msg["value"][k] == v.id)
                        .cloned()
                        .context("Rescan the library to compare these files.")
                };
                let (a, b) = (find(0)?, find(1)?);
                let key = format!(
                    "{}:{}",
                    inspection::cache_key(&a),
                    inspection::cache_key(&b)
                );
                let flag = Arc::new(AtomicBool::new(false));
                self.comparison = Some((key.clone(), flag.clone()));
                let proxy = self.proxy.clone();
                let n = self.serial;
                std::thread::spawn(move || {
                    post(
                        &proxy,
                        Msg::Compared(n, key, health::identical(&a, &b, &flag)),
                    )
                });
            }
            "save" => {
                self.change(msg["value"].clone())?;
                send(view, "saved", Value::Null);
            }
            "copy" => {
                ensure!(
                    self.server.is_some(),
                    "Start sharing to copy the add-on link."
                );
                arboard::Clipboard::new()?.set_text(format!("{}/manifest.json", self.s.base()))?;
                send(view, "toast", json!("Private link copied"));
            }
            "browse" => {
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_title("Choose a media folder")
                        .pick_folder()
                    {
                        post(&proxy, Msg::Folder(p.to_string_lossy().into_owned()));
                    }
                });
            }
            "match" => {
                let local = msg["value"]["local"].as_str().unwrap_or("").to_owned();
                ensure!(self.s.online, "Enable matching first.");
                let kind = self
                    .data
                    .read()
                    .unwrap()
                    .movies
                    .iter()
                    .find(|m| m.id == local)
                    .context("Select a title first.")?
                    .kind();
                let id = msg["value"]["id"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .to_lowercase();
                let proxy = self.proxy.clone();
                let dir = config::profile(&self.root);
                let serial = self.serial;
                std::thread::spawn(move || {
                    let result =
                        config::open(&dir).and_then(|db| catalog::manual(&db, &local, &id, kind));
                    post(&proxy, Msg::Matched(serial, result));
                });
            }
            "refresh" => {
                self.ips = config::addresses();
                if let Some(m) = &self.monitor {
                    self.progress.busy = true;
                    let _ = m.refresh.try_send(());
                }
            }
            "reveal" => {
                let lib = self.data.read().unwrap().clone();
                let path = lib
                    .items()
                    .flat_map(|m| &m.versions)
                    .find(|v| msg["value"] == v.id)
                    .map(|v| v.path.clone())
                    .context("File no longer indexed. Refresh the library.")?;
                let p = path
                    .to_string_lossy()
                    .replace(r"\\?\UNC\", r"\\")
                    .replace(r"\\?\", "");
                std::process::Command::new("explorer.exe")
                    .arg(format!("/select,{p}"))
                    .spawn()?;
            }
            "ready" => {}
            "dismiss" => {}
            a => self.studio(a, &msg["value"], view)?,
        }
        Ok(())
    }
}

pub(super) fn send(view: &Option<WebView>, kind: &str, value: Value) {
    if let Some(v) = view {
        let _ = v.evaluate_script(&format!("window.receive?.('{kind}',{value})"));
    }
}
