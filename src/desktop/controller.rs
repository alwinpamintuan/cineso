//! XInput on the focused Cinema Mode window. No polling when the mode is closed.
use super::{Msg, Proxy};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tao::{platform::windows::WindowExtWindows, window::Window};
use windows_sys::Win32::UI::{Input::XboxController::*, WindowsAndMessaging::GetForegroundWindow};

fn button(pad: &XINPUT_GAMEPAD) -> Option<&'static str> {
    for (mask, name) in [
        (XINPUT_GAMEPAD_A, "Enter"),
        (XINPUT_GAMEPAD_B, "Escape"),
        (XINPUT_GAMEPAD_DPAD_UP, "ArrowUp"),
        (XINPUT_GAMEPAD_DPAD_DOWN, "ArrowDown"),
        (XINPUT_GAMEPAD_DPAD_LEFT, "ArrowLeft"),
        (XINPUT_GAMEPAD_DPAD_RIGHT, "ArrowRight"),
    ] {
        if pad.wButtons & mask != 0 {
            return Some(name);
        }
    }
    let x = pad.sThumbLX as i32;
    let y = pad.sThumbLY as i32;
    if x.abs().max(y.abs()) < 21000 {
        return None;
    }
    Some(if x.abs() > y.abs() {
        if x < 0 { "ArrowLeft" } else { "ArrowRight" }
    } else if y > 0 {
        "ArrowUp"
    } else {
        "ArrowDown"
    })
}
pub(super) struct Controller(Arc<AtomicBool>);
impl Drop for Controller {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release)
    }
}
pub(super) fn listen(window: &Window, proxy: Proxy) -> Controller {
    let hwnd = window.hwnd();
    let active = Arc::new(AtomicBool::new(true));
    let handle = Controller(active.clone());
    std::thread::spawn(move || {
        let mut last = None;
        let mut repeat = Instant::now();
        while active.load(Ordering::Acquire) {
            let mut key = None;
            let mut connected = false;
            if unsafe { GetForegroundWindow() } as isize == hwnd {
                for n in 0..4 {
                    let mut input = XINPUT_STATE::default();
                    if unsafe { XInputGetState(n, &mut input) } == 0 {
                        connected = true;
                        key = button(&input.Gamepad);
                        if key.is_some() {
                            break;
                        }
                    }
                }
            }
            if let Some(k) = key
                && (key != last || k.starts_with("Arrow") && Instant::now() >= repeat)
            {
                if proxy.send_event(Msg::Controller(k)).is_err() {
                    break;
                }
                repeat =
                    Instant::now() + Duration::from_millis(if key != last { 430 } else { 150 });
            }
            last = key;
            std::thread::sleep(Duration::from_millis(if connected { 35 } else { 450 }));
        }
    });
    handle
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controller_ignores_drift_and_prioritizes_buttons() {
        let mut p = XINPUT_GAMEPAD {
            sThumbLX: 100,
            ..Default::default()
        };
        assert_eq!(button(&p), None);
        p.sThumbLY = i16::MIN;
        assert_eq!(button(&p), Some("ArrowDown"));
        p.wButtons = XINPUT_GAMEPAD_B;
        assert_eq!(button(&p), Some("Escape"));
        p.wButtons = XINPUT_GAMEPAD_A;
        assert_eq!(button(&p), Some("Enter"));
    }
}
