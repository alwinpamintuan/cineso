//! Locally scoped editing, cover extraction and optional rendering jobs.
use super::{App, Msg, ipc::send, post};
use anyhow::{Context, Result, ensure};
use cineso::{
    config::{self, backup},
    library::{catalog, personal::Note},
    media::{artwork, reels},
};
use rfd::FileDialog;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wry::WebView;

impl App {
    pub(super) fn studio(
        &mut self,
        action: &str,
        val: &Value,
        view: &Option<WebView>,
    ) -> Result<()> {
        let dir = config::profile(&self.root);
        let art = dir.join("artwork");
        let proxy = self.proxy.clone();
        let serial = self.serial;
        let result = move |res| post(&proxy, Msg::Studio(serial, res));
        let dialog = || FileDialog::new().add_filter("Cineso JSON", &["json"]);
        match action {
            "personalCopy" => {
                ensure!(self.server.is_some(), "Start sharing first.");
                let base = self
                    .s
                    .private_base(val.as_str().unwrap_or(""))
                    .context("Enable sharing for this personal folder first.")?;
                arboard::Clipboard::new()?.set_text(format!("{base}/manifest.json"))?;
                send(view, "toast", json!("Personal link copied"));
                return Ok(());
            }
            "backup" => {
                let cfg = self.s.clone();
                std::thread::spawn(move || {
                    result((|| {
                        if let Some(path) =
                            dialog().set_file_name("Cineso library.json").save_file()
                        {
                            backup::export(&config::open(&dir)?, &cfg, &art, &path)?;
                            Ok(json!({"notice":"Library backup saved"}))
                        } else {
                            Ok(Value::Null)
                        }
                    })())
                });
                return Ok(());
            }
            "restore" => {
                ensure!(
                    self.server.is_none() && self.reel.is_none() && !self.progress.busy,
                    "Wait for scanning and reels to finish, then stop sharing to restore."
                );
                if let Some(path) = dialog().pick_file() {
                    self.monitor = None;
                    let restored = backup::restore(&self.db, &self.s, &art, &path);
                    if let Ok(s) = &restored {
                        self.s = s.clone();
                        self.auto = false;
                    }
                    self.scan();
                    restored?;
                    send(view, "restored", Value::Null);
                }
                return Ok(());
            }
            "cancelReel" => {
                if let Some((_, flag)) = &self.reel {
                    flag.store(true, Ordering::Relaxed);
                }
                return Ok(());
            }
            _ => {}
        }
        let id = val["id"].as_str().context("Choose a title.")?.to_owned();
        let library = self.data.read().unwrap().clone();
        let item = library.item(&id)?;
        match action {
            "editNote" => send(
                view,
                "studio",
                json!({"id":id,"note":Note::get(&self.db,&id)?}),
            ),
            "saveNote" | "favorite" => {
                ensure!(item.meta["reel"] != true, "Edit the original album.");
                let n = if action == "favorite" {
                    let mut n = Note::get(&self.db, &id)?;
                    n.favorite = val["favorite"] == true;
                    n
                } else {
                    serde_json::from_value::<Note>(val["note"].clone())?
                };
                for image in [&n.cover, &n.background, &n.logo] {
                    if let Some(key) = image.strip_prefix("art:") {
                        artwork::read(&art, key)?;
                    }
                }
                n.put(&self.db, &id)?;
                if let Some(m) = &self.monitor {
                    let _ = m.refresh.try_send(());
                }
                send(
                    view,
                    "studio",
                    json!({"id":id,"saved":true,"notice":"Library updated"}),
                );
            }
            "choices" => {
                ensure!(
                    self.s.online && !item.meta["personal"].is_string(),
                    "Only movies and TV shows can use matching."
                );
                let query = val["name"].as_str().unwrap_or("").trim().to_string();
                let kind = item.kind();
                std::thread::spawn(move || {
                    result(
                        catalog::candidates(&query, kind)
                            .map(|items| json!({"id":id,"choices":items,"query":query})),
                    )
                });
            }
            "cover" | "frame" => {
                let v = item
                    .versions
                    .first()
                    .context("No video available.")?
                    .clone();
                let capture = action == "frame";
                let ms = val["ms"].as_u64().unwrap_or_default();
                let field = if val["field"] == "logo" {
                    "logo"
                } else if val["field"] == "background" {
                    "background"
                } else {
                    "cover"
                };
                std::thread::spawn(move || {
                    result((|| {
                        let code = if capture {
                            artwork::frame(&art, &v, ms)?
                        } else {
                            let Some(file) = FileDialog::new()
                                .add_filter("JPEG or PNG", &["jpg", "jpeg", "png"])
                                .pick_file()
                            else {
                                return Ok(Value::Null);
                            };
                            ensure!(
                                file.metadata()?.len() <= 8 * 1024 * 1024,
                                "Choose an image up to 8 MB."
                            );
                            artwork::custom(&art, &std::fs::read(file)?)?
                        };
                        Ok(json!({"id":id,"field":field,"image":code,"ms":ms,"capture":capture}))
                    })())
                });
            }
            "exportNote" | "importNote" => {
                let export = action == "exportNote";
                let n = val["note"].clone();
                std::thread::spawn(move || {
                    result((|| {
                        if export {
                            if let Some(file) =
                                dialog().set_file_name("Title.cineso.json").save_file()
                            {
                                backup::export_note(serde_json::from_value(n)?, &art, &file)?;
                                return Ok(json!({"notice":"Metadata saved"}));
                            }
                        } else if let Some(file) = dialog().pick_file() {
                            return Ok(
                                json!({"id":id,"imported":backup::import_note(&art,&file)?}),
                            );
                        }
                        Ok(Value::Null)
                    })())
                });
            }
            "playReel" => {
                use std::os::windows::ffi::OsStrExt;
                let path = &item.versions[0].path;
                ensure!(
                    item.meta["reel"] == true
                        && path.extension().is_some_and(|s| s == "mp4")
                        && path.parent()
                            == Some(std::fs::canonicalize(dir.join(".reels"))?.as_path())
                        && std::fs::canonicalize(path)? == *path,
                    "Choose a current memory reel."
                );
                let normal = path.to_string_lossy().replace(r"\\?\", "");
                let wide = std::ffi::OsStr::new(&normal)
                    .encode_wide()
                    .chain([0])
                    .collect::<Vec<_>>();
                // A user click opens only a generated local MP4, with no command or arguments.
                let result = unsafe {
                    windows_sys::Win32::UI::Shell::ShellExecuteW(
                        std::ptr::null_mut(),
                        windows_sys::w!("open"),
                        wide.as_ptr(),
                        std::ptr::null(),
                        std::ptr::null(),
                        1,
                    )
                };
                ensure!(
                    result as usize > 32,
                    "Choose a default Windows app for MP4 playback."
                );
            }
            "makeReel" => {
                ensure!(
                    self.reel.is_none() && item.meta["album"] == true,
                    "Choose one album at a time."
                );
                let album = item.clone();
                let proxy = self.proxy.clone();
                let flag = Arc::new(AtomicBool::new(false));
                self.reel = Some(("Preparing reel…".into(), flag.clone()));
                std::thread::spawn(move || {
                    let r = reels::create(&dir, &album, &flag, |i| {
                        post(
                            &proxy,
                            Msg::Rendering(format!(
                                "Creating reel   {i} / {}",
                                album.versions.len()
                            )),
                        )
                    });
                    post(&proxy, Msg::Rendered(r));
                });
            }
            _ => {}
        }
        Ok(())
    }
}
