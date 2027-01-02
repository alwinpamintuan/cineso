//! Window state and optional desktop notifications stay local to this PC.
use anyhow::{Result, ensure};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    window::{Fullscreen, ResizeDirection, Window},
};

#[derive(Default, Serialize, Deserialize, PartialEq, Clone, Copy)]
struct Placement {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    max: bool,
}

#[derive(Default)]
pub(super) struct Shell {
    pub prefs: Value,
    pub pending: Option<String>,
    placement: Option<Placement>,
    library: Option<HashSet<String>>,
    active: HashSet<(std::net::IpAddr, String)>,
}

impl Shell {
    pub fn load(db: &Connection) -> Result<Self> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS desktop(key TEXT PRIMARY KEY, data TEXT NOT NULL);",
        )?;
        let read = |key: &str| {
            db.query_row("SELECT data FROM desktop WHERE key=?1", [key], |r| {
                r.get::<_, String>(0)
            })
            .unwrap_or_default()
        };
        Ok(Self {
            prefs: serde_json::from_str(&read("prefs")).unwrap_or_default(),
            placement: serde_json::from_str(&read("placement")).ok(),
            ..Default::default()
        })
    }
    pub fn save(&mut self, db: &Connection, value: &Value) -> Result<()> {
        ensure!(
            value.is_object() && value.to_string().len() <= 8192,
            "Invalid desktop preferences."
        );
        db.execute(
            "INSERT OR REPLACE INTO desktop VALUES('prefs',?1)",
            [value.to_string()],
        )?;
        self.prefs = value.clone();
        Ok(())
    }
    pub fn prevent_offscreen(&self, w: &Window) {
        let Some(p) = self.placement else { return };
        for monitor in w.available_monitors() {
            let origin = monitor.position();
            let size = monitor.size();
            let scale = monitor.scale_factor();
            let right = origin.x + size.width as i32;
            let bottom = origin.y + size.height as i32;
            if p.x < origin.x - 40
                || p.y < origin.y - 10
                || p.x >= right - 180
                || p.y >= bottom - 100
            {
                continue;
            }
            let width = (p.w as f64).max(750.).min(size.width as f64 / scale);
            let height = (p.h as f64).max(530.).min(size.height as f64 / scale);
            w.set_outer_position(PhysicalPosition::new(
                p.x.min(right - (width * scale) as i32).max(origin.x),
                p.y.min(bottom - (height * scale) as i32).max(origin.y),
            ));
            w.set_inner_size(LogicalSize::new(width, height));
            if p.max {
                w.set_maximized(true);
            }
            return;
        }
    }
    pub fn remember(&mut self, w: &Window, db: &Connection) {
        if w.fullscreen().is_some() || w.is_minimized() {
            return;
        }
        let Ok(origin) = w.outer_position() else {
            return;
        };
        let size = w.inner_size().to_logical::<u32>(w.scale_factor());
        let mut p = Placement {
            x: origin.x,
            y: origin.y,
            w: size.width,
            h: size.height,
            max: false,
        };
        if w.is_maximized() {
            p = self.placement.unwrap_or(Placement {
                x: p.x.max(0),
                y: p.y.max(0),
                w: 1080,
                h: 712,
                max: false,
            });
            p.max = true;
        }
        if self.placement != Some(p) && p.w >= 740 && p.h >= 510 && p.x > -30000 {
            self.placement = Some(p);
            let _ = db.execute(
                "INSERT OR REPLACE INTO desktop VALUES('placement',?1)",
                [serde_json::to_string(&p).unwrap()],
            );
        }
    }
    pub fn watch_library(&mut self, data: &cineso::library::Library) {
        let ids = data
            .movies
            .iter()
            .flat_map(|m| &m.versions)
            .map(|v| v.id.clone())
            .collect::<HashSet<_>>();
        if self.prefs["newFiles"] == true
            && let Some(old) = &self.library
            && ids.difference(old).next().is_some()
        {
            notify("New videos in your library");
        }
        self.library = Some(ids);
    }
    pub fn watch_activity(&mut self, live: &cineso::server::activity::Activity) {
        let ids = live
            .sessions
            .iter()
            .map(|s| (s.record.ip, s.video_id.clone()))
            .collect::<HashSet<_>>();
        if self.prefs["streams"] == true {
            if ids.difference(&self.active).next().is_some() {
                notify("A local stream started");
            }
            if self.active.difference(&ids).next().is_some() {
                notify("A streaming session ended");
            }
        }
        self.active = ids;
    }
}
pub(super) fn controls(w: &Window, a: &str) {
    use ResizeDirection::*;
    match a {
        "drag" => {
            let _ = w.drag_window();
        }
        "max" => w.set_maximized(!w.is_maximized()),
        "min" => w.set_minimized(true),
        "cinema" => w.set_fullscreen(Some(Fullscreen::Borderless(w.current_monitor()))),
        "normal" => w.set_fullscreen(None),
        _ => {
            let direction = match a {
                "nw" => NorthWest,
                "ne" => NorthEast,
                "se" => SouthEast,
                "sw" => SouthWest,
                "s" => South,
                "n" => North,
                "w" => West,
                "e" => East,
                _ => return,
            };
            let _ = w.drag_resize_window(direction);
        }
    }
}
fn notify(text: &str) {
    if toast(text).is_err() {
        eprintln!("Windows notifications unavailable.");
    }
}
fn toast(text: &str) -> Result<()> {
    use windows::{
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
        core::HSTRING,
    };
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Classes\AppUserModelId\Cineso.Desktop")?;
    key.set_value("DisplayName", &"Cineso")?;
    let doc = XmlDocument::new()?;
    // Fixed messages only. Titles, addresses and paths stay out of the action center.
    doc.LoadXml(&HSTRING::from(format!(r#"<toast><visual><binding template="ToastGeneric"><text>Cineso</text><text>{text}</text></binding></visual></toast>"#)))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("Cineso.Desktop"))?
        .Show(&ToastNotification::CreateToastNotification(&doc)?)?;
    Ok(())
}
