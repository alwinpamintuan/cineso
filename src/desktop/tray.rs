use super::{Msg, Proxy, post};
use anyhow::Result;
use serde_json::json;
use tray_icon::{
    MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

pub(super) struct Tray {
    icon: tray_icon::TrayIcon,
    normal: tray_icon::Icon,
    playing: tray_icon::Icon,
    previous: Option<(bool, bool, usize)>,
    activity: MenuItem,
    toggle: MenuItem,
    copy: MenuItem,
}

impl Tray {
    pub(super) fn new(proxy: &Proxy, rgba: Vec<u8>) -> Result<Self> {
        let open = MenuItem::with_id("goto-home", "Home", true, None);
        let live = MenuItem::with_id("goto-activity", "Live activity", true, None);
        let connect = MenuItem::with_id("goto-connect", "Connect a device", true, None);
        let activity = MenuItem::with_id("status", "No active streams", false, None);
        let toggle = MenuItem::with_id("toggle", "Start sharing", true, None);
        let copy = MenuItem::with_id("copy", "Copy add-on link", false, None);
        let refresh = MenuItem::with_id("refresh", "Rescan library", true, None);
        let quit = MenuItem::with_id("quit", "Quit Cineso", true, None);
        let menu = Menu::with_items(&[
            &activity,
            &PredefinedMenuItem::separator(),
            &open,
            &live,
            &connect,
            &PredefinedMenuItem::separator(),
            &toggle,
            &copy,
            &refresh,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;
        let normal = tray_icon::Icon::from_rgba(rgba.clone(), 64, 64)?;
        let mut marked = rgba;
        // High-contrast mint badge remains visible at notification-area sizes.
        for y in 0_i32..64 {
            for x in 0_i32..64 {
                let d = (x - 51).pow(2) + (y - 51).pow(2);
                if d <= 196 {
                    let i = ((64 * y + x) * 4) as usize;
                    let color = if d <= 100 {
                        [115, 214, 170, 255]
                    } else {
                        [14, 14, 16, 255]
                    };
                    marked[i..i + 4].copy_from_slice(&color);
                }
            }
        }
        let playing = tray_icon::Icon::from_rgba(marked, 64, 64)?;
        let tray = TrayIconBuilder::new()
            .with_icon(normal.clone())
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

        Ok(Self {
            icon: tray,
            normal,
            playing,
            activity,
            previous: None,
            toggle,
            copy,
        })
    }

    pub(super) fn sync(&mut self, sharing: bool, valid: bool, count: usize) {
        if self.previous == Some((sharing, valid, count)) {
            return;
        }
        if self.previous.is_none_or(|(_, _, n)| (n > 0) != (count > 0)) {
            let _ = self.icon.set_icon(Some(if count > 0 {
                self.playing.clone()
            } else {
                self.normal.clone()
            }));
        }
        self.previous = Some((sharing, valid, count));
        let label = match count {
            0 => "No active streams".to_owned(),
            1 => "1 active stream".to_owned(),
            n => format!("{n} active streams"),
        };
        self.activity.set_text(&label);
        self.toggle.set_text(if sharing {
            "Stop sharing"
        } else {
            "Start sharing"
        });
        self.toggle.set_enabled(sharing || valid);
        self.copy.set_enabled(sharing);
        let tip = if count > 0 {
            format!("Cineso / {label}")
        } else if sharing {
            "Cineso (sharing)".into()
        } else {
            "Cineso (not sharing)".into()
        };
        let _ = self.icon.set_tooltip(Some(tip));
    }
}
