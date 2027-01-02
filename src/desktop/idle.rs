//! An idle connection is insufficient evidence that a paused player is done.
//! Only count time in the tray after the server has stopped completely.
use super::App;
use cineso::updates;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct IdleInstall(Option<Instant>);

impl IdleInstall {
    pub fn ready(&mut self, app: &App, hidden: bool) -> bool {
        let eligible = hidden
            && app.s.auto_update
            && app.s.idle_install
            && !app.tools_busy
            && app.comparison.is_none()
            && app.reel.is_none()
            && app.error.is_empty()
            && updates::can_restart(app.server.is_some(), app.auto, &app.update);
        self.elapsed(Instant::now(), eligible) && !app.progress.busy
    }

    fn elapsed(&mut self, now: Instant, eligible: bool) -> bool {
        if !eligible {
            self.0 = None;
            return false;
        }
        now.duration_since(*self.0.get_or_insert(now)) >= Duration::from_secs(300)
    }

    pub fn reset(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_five_uninterrupted_minutes() {
        let mut timer = IdleInstall::default();
        let now = Instant::now();
        let after = |s| now + Duration::from_secs(s);
        assert!(!timer.elapsed(now, true));
        assert!(!timer.elapsed(after(299), true));
        assert!(!timer.elapsed(after(300), false));
        assert!(!timer.elapsed(after(310), true));
        assert!(!timer.elapsed(after(609), true));
        assert!(timer.elapsed(after(610), true));
        timer.reset();
        assert!(!timer.elapsed(after(611), true));
    }
}
