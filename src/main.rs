#![windows_subsystem = "windows"]
mod catalog;
mod config;
mod health;
mod inspection;
mod library;
mod monitor;
mod server;
mod subtitles;
#[cfg(test)]
mod tests;
mod updates;

use anyhow::{Context, Result, ensure};
use config::Settings;
use serde_json::{Value, json};
use std::path::PathBuf;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, Theme, Window, WindowBuilder},
};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use wry::{WebContext, WebView, WebViewBuilder};

enum Msg {
    AutoCheck,
    Update(updates::Status),
    Action(String),
    Progress(u64, monitor::Progress),
    Compared(u64, String, Result<bool>),
    Folder(String),
    Matched(u64, Result<String>),
    Show,
}
type Proxy = EventLoopProxy<Msg>;
fn post(proxy: &Proxy, event: Msg) {
    let _ = proxy.send_event(event);
}
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
struct App {
    update: updates::Status,
    comparison: Option<(String, Arc<AtomicBool>)>,
    results: std::collections::HashMap<String, bool>,
    root: PathBuf,
    db: rusqlite::Connection,
    s: Settings,
    data: library::Shared,
    monitor: Option<monitor::Monitor>,
    progress: monitor::Progress,
    server: Option<server::Server>,
    proxy: Proxy,
    serial: u64,
    auto: bool,
    error: String,
    ips: Vec<String>,
}
impl App {
    fn check_updates(&mut self, manual: bool) {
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
    fn scan(&mut self) {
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
    fn toggle(&mut self) -> Result<()> {
        self.auto = false;
        if let Some(s) = self.server.take() {
            s.stop();
        } else {
            ensure!(
                self.progress.valid,
                "Choose an accessible media folder and wait for the scan to finish."
            );
            self.server = Some(server::Server::start(self.s.clone(), self.data.clone())?);
        }
        Ok(())
    }
    fn change(&mut self, val: Value) -> Result<()> {
        let mut next: Settings =
            serde_json::from_value(val.clone()).context("Check the folder, address and port.")?;
        next.folder = next.folder.trim().trim_matches('"').into();
        for p in &mut next.extra {
            *p = p.trim().trim_matches('"').into();
        }
        let folder = next.folder != self.s.folder || next.extra != self.s.extra;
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
        }
        self.s = next;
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
    fn snapshot(&self) -> Value {
        let data = self.data.read().unwrap().clone();
        let movies = data
            .movies
            .iter()
            .map(|m| {
                let mut row = json!(m);
                if m.kind() == "series" {
                    row["meta"] = m.detail();
                    row["gaps"] = json!(health::gaps(m));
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
                row
            })
            .collect::<Vec<_>>();
        json!({
            "config":self.s.public(),"ips":self.ips,"progress":self.progress,"movies":movies,
            "candidates":health::candidates(&data),"comparison":self.comparison.as_ref().map(|c|&c.0),
            "results":self.results,"sharing":self.server.is_some(),"error":self.error,
            "version":env!("CARGO_PKG_VERSION"),"update":self.update
        })
    }
    fn action(&mut self, msg: &Value, view: &Option<WebView>) -> Result<()> {
        match msg["action"].as_str().unwrap_or("") {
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
                    .movies
                    .iter()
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
            _ => {}
        }
        Ok(())
    }
}
fn send(view: &Option<WebView>, kind: &str, value: Value) {
    if let Some(v) = view {
        let _ = v.evaluate_script(&format!("window.receive?.('{kind}',{value})"));
    }
}
fn webview(window: &Window, app: &App) -> Result<WebView> {
    let mut ctx = WebContext::new(Some(config::profile(&app.root).join("WebView")));
    let html = include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("<!--MARK-->", include_str!("../ui/logo.svg"))
        .replace("/*APP*/", include_str!("../ui/app.js"));
    let proxy = app.proxy.clone();
    Ok(WebViewBuilder::new_with_web_context(&mut ctx)
        .with_html(html)
        .with_background_color((20, 20, 24, 255))
        .with_navigation_handler(|u| u == "about:blank" || u.starts_with("data:text/html"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_ipc_handler(move |r| post(&proxy, Msg::Action(r.body().clone())))
        .build(window)?)
}
fn single_instance(proxy: Proxy) -> Result<bool> {
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::{CreateEventW, SetEvent, WaitForSingleObject},
    };
    // Preserve the existing desktop event name so two builds cannot share a profile concurrently.
    let name = "Local\\Cineso.Desktop.Show.v3\0"
        .encode_utf16()
        .collect::<Vec<_>>();
    // The named event lives for the process lifetime. Later launches wake the tray instance.
    unsafe {
        let handle = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            SetEvent(handle);
            return Ok(false);
        }
        let raw = handle as usize;
        std::thread::spawn(move || {
            while WaitForSingleObject(raw as _, u32::MAX) == 0 {
                post(&proxy, Msg::Show);
            }
        });
    }
    Ok(true)
}
fn run() -> Result<()> {
    if updates::finish_if_helper()? {
        return Ok(());
    }
    let events = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = events.create_proxy();
    if !single_instance(proxy.clone())? {
        return Ok(());
    }
    let root = config::data_root();
    let db = config::open(&config::profile(&root))?;
    let s = config::load(&db, &root)?;
    let hidden = std::env::args().any(|s| s == "--startup") && s.startup;
    let Some(update) = updates::initial(&root, &s, hidden)? else {
        return Ok(());
    };
    let mut app = App {
        update,
        comparison: None,
        results: Default::default(),
        auto: hidden && s.auto_share,
        root,
        db,
        s,
        data: Default::default(),
        monitor: None,
        progress: Default::default(),
        server: None,
        proxy: proxy.clone(),
        serial: 0,
        error: String::new(),
        ips: config::addresses(),
    };
    let rgba = include_bytes!("../ui/icon.rgba").to_vec();
    let window = WindowBuilder::new()
        .with_title("Cineso")
        .with_theme(Some(Theme::Dark))
        .with_inner_size(LogicalSize::new(1080., 712.))
        .with_min_inner_size(LogicalSize::new(750., 530.))
        .with_visible(!hidden)
        .with_window_icon(Some(Icon::from_rgba(rgba.clone(), 64, 64)?))
        .build(&events)?;
    let mut view = if hidden {
        None
    } else {
        Some(webview(&window, &app)?)
    };
    let open = MenuItem::with_id("show", "Open Cineso", true, None);
    let toggle = MenuItem::with_id("toggle", "Start sharing", true, None);
    let copy = MenuItem::with_id("copy", "Copy add-on link", false, None);
    let refresh = MenuItem::with_id("refresh", "Rescan library", true, None);
    let quit = MenuItem::with_id("quit", "Quit Cineso", true, None);
    let menu = Menu::with_items(&[
        &open,
        &toggle,
        &copy,
        &refresh,
        &PredefinedMenuItem::separator(),
        &quit,
    ])?;
    let tray = TrayIconBuilder::new()
        .with_icon(tray_icon::Icon::from_rgba(rgba, 64, 64)?)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Cineso")
        .build()?;
    let p = proxy.clone();
    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        if ev.id.as_ref() == "show" {
            post(&p, Msg::Show)
        } else {
            post(
                &p,
                Msg::Action(json!({"action":ev.id.as_ref()}).to_string()),
            )
        }
    }));
    let p = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |ev| {
        if matches!(
            ev,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
        ) {
            post(&p, Msg::Show)
        }
    }));
    app.scan();
    let timer = proxy.clone();
    let skip_first = app.update.failed;
    std::thread::spawn(move || {
        if !skip_first {
            std::thread::sleep(std::time::Duration::from_secs(8));
            post(&timer, Msg::AutoCheck);
        }
        loop {
            std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
            if timer.send_event(Msg::AutoCheck).is_err() {
                break;
            }
        }
    });
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _ = &tray;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                window.set_visible(false);
                view = None;
                return;
            }
            Event::UserEvent(Msg::AutoCheck) => app.check_updates(false),
            Event::UserEvent(Msg::Update(status)) => app.update = status,
            Event::UserEvent(Msg::Show) => {
                if view.is_none() {
                    match webview(&window, &app) {
                        Ok(v) => view = Some(v),
                        Err(e) => {
                            show_error(&e.to_string());
                            return;
                        }
                    }
                }
                window.set_visible(true);
                window.set_minimized(false);
                window.set_focus();
            }
            Event::UserEvent(Msg::Compared(n, key, result)) if n == app.serial => {
                app.comparison = None;
                match result {
                    Ok(same) => {
                        app.results.insert(key, same);
                        send(
                            &view,
                            "toast",
                            json!(if same {
                                "Identical files"
                            } else {
                                "Different files"
                            }),
                        );
                    }
                    Err(e) => send(&view, "toast", json!(e.to_string())),
                }
            }
            Event::UserEvent(Msg::Matched(n, result)) if n == app.serial => match result {
                Ok(text) => {
                    send(&view, "toast", json!(text));
                    if let Some(m) = &app.monitor {
                        let _ = m.refresh.try_send(());
                    }
                }
                Err(e) => app.error = e.to_string(),
            },
            Event::UserEvent(Msg::Folder(path)) => {
                send(&view, "folder", json!(path));
                return;
            }
            Event::UserEvent(Msg::Action(raw)) => {
                let Ok(msg) = serde_json::from_str::<Value>(&raw) else {
                    return;
                };
                if msg["action"] == "restartUpdate" {
                    if !updates::can_restart(app.server.is_some(), app.auto, &app.update) {
                        send(&view, "toast", json!("Updates wait until sharing is off."));
                        return;
                    }
                    match updates::handoff(&app.root, &app.s, false) {
                        Ok(true) => {
                            *flow = ControlFlow::Exit;
                            return;
                        }
                        Ok(false) => {
                            app.update =
                                updates::Status::error(anyhow::anyhow!("Check for updates again."))
                        }
                        Err(err) => app.update = updates::Status::error(err),
                    }
                    send(&view, "state", app.snapshot());
                    return;
                }
                if msg["action"] == "quit" {
                    if let Some(s) = app.server.take() {
                        s.stop();
                    }
                    *flow = ControlFlow::Exit;
                    return;
                }
                if msg["action"] != "ready" {
                    app.error.clear();
                }
                if let Err(e) = app.action(&msg, &view) {
                    app.error = e.to_string();
                    if view.is_none() {
                        post(&app.proxy, Msg::Show)
                    }
                }
            }
            Event::UserEvent(Msg::Progress(n, pr)) if n == app.serial => {
                app.progress = pr;
                if app.auto
                    && app.progress.valid
                    && app.server.is_none()
                    && let Err(e) = app.toggle()
                {
                    app.error = e.to_string();
                    post(&app.proxy, Msg::Show)
                }
            }
            _ => return,
        }
        let sharing = app.server.is_some();
        toggle.set_text(if sharing {
            "Stop sharing"
        } else {
            "Start sharing"
        });
        toggle.set_enabled(sharing || app.progress.valid);
        copy.set_enabled(sharing);
        let _ = tray.set_tooltip(Some(if sharing {
            "Cineso (sharing)"
        } else {
            "Cineso (not sharing)"
        }));
        if view.is_some() {
            send(&view, "state", app.snapshot());
        }
    });
}
fn show_error(s: &str) {
    rfd::MessageDialog::new()
        .set_title("Cineso")
        .set_level(rfd::MessageLevel::Error)
        .set_description(s)
        .show();
}
fn main() {
    if let Err(e) = run() {
        show_error(&format!("{e:#}"));
    }
}
