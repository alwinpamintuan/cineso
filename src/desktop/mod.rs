//! Owns the Windows event loop and coordinates the tray, WebView and workers.
mod activity;
mod app;
mod cinema;
mod collections;
mod controller;
mod idle;
mod ipc;
mod shell;
mod studio;
mod tools;
mod tray;
mod window;

use anyhow::Result;
use cineso::{
    config::{self, Settings},
    library::{self, monitor},
    server, updates,
};
use ipc::send;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, atomic::AtomicBool};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, Theme, WindowBuilder},
};
use window::{single_instance, webview};

enum Msg {
    Tick,
    Controller(&'static str),
    Cinema(u64, bool, Value),
    AutoCheck,
    Update(updates::Status),
    Action(String),
    Collection(u64, Value),
    Progress(u64, monitor::Progress),
    Compared(u64, String, Result<bool>),
    Folder(String),
    Studio(u64, Result<Value>),
    Rendering(String),
    Rendered(Result<()>),
    Matched(u64, Result<String>),
    Show,
}

type Proxy = EventLoopProxy<Msg>;
fn post(proxy: &Proxy, event: Msg) {
    let _ = proxy.send_event(event);
}

struct App {
    shell: shell::Shell,
    tools_busy: bool,
    dashboard: activity::Dashboard,
    update: updates::Status,
    reel: Option<(String, Arc<AtomicBool>)>,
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
    let startup = std::env::args().any(|s| s == "--startup") && s.startup;
    let hidden = startup || std::env::args().any(|s| s == updates::TRAY_ONLY);
    let Some(update) = updates::initial(&root, &s, startup)? else {
        return Ok(());
    };
    let mut app = App {
        shell: shell::Shell::load(&db)?,
        tools_busy: false,
        update,
        comparison: None,
        reel: None,
        results: Default::default(),
        auto: startup && s.auto_share,
        dashboard: activity::Dashboard::load(&db)?,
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
    let rgba = include_bytes!("../../resources/icon.rgba").to_vec();
    let window = WindowBuilder::new()
        .with_title("Cineso")
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_theme(Some(Theme::Dark))
        .with_inner_size(LogicalSize::new(1080., 712.))
        .with_min_inner_size(LogicalSize::new(750., 530.))
        .with_visible(!hidden)
        .with_window_icon(Some(Icon::from_rgba(rgba.clone(), 64, 64)?))
        .build(&events)?;
    app.shell.prevent_offscreen(&window);
    let mut view = if hidden {
        None
    } else {
        Some(webview(&window, &app)?)
    };
    let mut tray = tray::Tray::new(&proxy, rgba)?;
    let mut idle = idle::IdleInstall::default();
    let clock = proxy.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if clock.send_event(Msg::Tick).is_err() {
                break;
            }
        }
    });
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
    let mut controller = None;
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                controller = None;
                app.shell.remember(&window, &app.db);
                window.set_fullscreen(None);
                window.set_visible(false);
                view = None;
                return;
            }
            Event::UserEvent(Msg::Controller(key)) => {
                if controller.is_some() && window.fullscreen().is_some() {
                    send(&view, "controller", json!(key));
                }
                return;
            }
            Event::UserEvent(Msg::Tick) => {
                if view.is_some() {
                    app.shell.remember(&window, &app.db);
                }
                app.pulse(&view);
                app.shell.watch_activity(&app.dashboard.live);
                tray.sync(
                    app.server.is_some(),
                    app.progress.valid,
                    app.dashboard.live.sessions.len(),
                );
                if idle.ready(&app, view.is_none()) {
                    match updates::idle_handoff(&app.root, &app.s) {
                        Ok(true) => *flow = ControlFlow::Exit,
                        Ok(false) => {
                            app.update =
                                updates::Status::error(anyhow::anyhow!("Check for updates again."))
                        }
                        Err(err) => app.update = updates::Status::error(err),
                    }
                }
                return;
            }
            Event::UserEvent(Msg::AutoCheck) => app.check_updates(false),
            Event::UserEvent(Msg::Update(status)) => app.update = status,
            Event::UserEvent(Msg::Show) => {
                idle.reset();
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
                if let Some(dest) = &app.shell.pending {
                    send(&view, "navigate", json!(dest));
                }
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
            Event::UserEvent(Msg::Studio(n, result)) if n == app.serial => {
                match result {
                    Ok(data) => send(&view, "studio", data),
                    Err(e) => send(&view, "studio", json!({"failure":e.to_string()})),
                }
                return;
            }
            Event::UserEvent(Msg::Rendering(status)) => {
                if let Some((text, _)) = &mut app.reel {
                    *text = status
                }
            }
            Event::UserEvent(Msg::Rendered(result)) => {
                app.reel = None;
                match result {
                    Ok(()) => {
                        send(&view, "toast", json!("Reel created"));
                        if let Some(m) = &app.monitor {
                            let _ = m.refresh.try_send(());
                        }
                    }
                    Err(e) => app.error = e.to_string(),
                }
            }
            Event::UserEvent(Msg::Folder(path)) => {
                send(&view, "folder", json!(path));
                return;
            }
            Event::UserEvent(Msg::Cinema(n, is_tool, answer)) => {
                if is_tool {
                    app.tools_busy = false;
                    if matches!(answer["op"].as_str(), Some("repair" | "install"))
                        && let Some(m) = &app.monitor
                    {
                        let _ = m.refresh.try_send(());
                    }
                }
                if is_tool || n == app.serial {
                    send(&view, "cinema", answer);
                }
                return;
            }
            Event::UserEvent(Msg::Collection(n, response)) if n == app.serial => {
                send(&view, "collection", response);
                return;
            }
            Event::UserEvent(Msg::Action(raw)) => {
                idle.reset();
                let Ok(msg) = serde_json::from_str::<Value>(&raw) else {
                    return;
                };
                if msg["action"]
                    .as_str()
                    .is_some_and(|a| a.starts_with("collection"))
                {
                    app.collection_request(&msg);
                    return;
                }
                let action = msg["action"].as_str().unwrap_or_default();
                if let Some(dest) = action.strip_prefix("goto-") {
                    app.shell.pending = Some(dest.to_owned());
                    post(&app.proxy, Msg::Show);
                    return;
                }
                match action {
                    "navigated" => {
                        app.shell.pending = None;
                        return;
                    }
                    "window" => {
                        let op = msg["value"].as_str().unwrap_or_default();
                        if op == "cinema" {
                            controller = Some(controller::listen(&window, app.proxy.clone()));
                        } else if matches!(op, "close" | "normal") {
                            controller = None;
                        }
                        if op == "close" {
                            app.shell.remember(&window, &app.db);
                            window.set_fullscreen(None);
                            window.set_visible(false);
                            view = None;
                        } else {
                            shell::controls(&window, op);
                        }
                        return;
                    }
                    "desktop" => {
                        if let Err(e) = app.shell.save(&app.db, &msg["value"]) {
                            send(&view, "toast", json!(e.to_string()));
                        }
                        return;
                    }
                    "cinemaTask" => {
                        if let Err(e) = app.cinema(&msg) {
                            send(
                                &view,
                                "cinema",
                                json!({"op":msg["value"]["op"],"request":msg["value"]["request"],"data":{"error":e.to_string()}}),
                            );
                        }
                        return;
                    }
                    "ready" => {
                        send(&view, "state", app.snapshot());
                        if let Some(dest) = &app.shell.pending {
                            send(&view, "navigate", json!(dest));
                        }
                        return;
                    }
                    "restartUpdate" | "quit" if app.tools_busy => {
                        post(&app.proxy, Msg::Show);
                        app.error = "Wait for media tools to finish.".into();
                        return;
                    }
                    _ => {}
                }
                if msg["action"] == "restartUpdate" {
                    if app.reel.is_some()
                        || !updates::can_restart(app.server.is_some(), app.auto, &app.update)
                    {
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
                if msg["action"] == "quit" && app.reel.is_some() {
                    app.error = "Finish or cancel the current reel before quitting.".into();
                    post(&app.proxy, Msg::Show);
                    return;
                }
                if msg["action"] == "quit" {
                    app.stop_sharing();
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
                if !pr.busy && pr.valid {
                    app.shell.watch_library(&app.data.read().unwrap());
                }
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
        tray.sync(
            app.server.is_some(),
            app.progress.valid,
            app.dashboard.live.sessions.len(),
        );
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

pub fn launch() {
    if let Err(e) = run() {
        show_error(&format!("{e:#}"));
    }
}
