use super::{Msg, Proxy, post};
use anyhow::Result;
use serde_json::json;
use tray_icon::{
    MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

pub(super) struct Tray {
    icon: tray_icon::TrayIcon,
    toggle: MenuItem,
    copy: MenuItem,
}

impl Tray {
    pub(super) fn new(proxy: &Proxy, rgba: Vec<u8>) -> Result<Self> {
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

        Ok(Self {
            icon: tray,
            toggle,
            copy,
        })
    }

    pub(super) fn sync(&self, sharing: bool, valid: bool) {
        self.toggle.set_text(if sharing {
            "Stop sharing"
        } else {
            "Start sharing"
        });
        self.toggle.set_enabled(sharing || valid);
        self.copy.set_enabled(sharing);
        let _ = self.icon.set_tooltip(Some(if sharing {
            "Cineso (sharing)"
        } else {
            "Cineso (not sharing)"
        }));
    }
}
