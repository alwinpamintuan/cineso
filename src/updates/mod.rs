//! Checks and staging are independent of the streaming runtime. Only a cold
//! launch or a restart with sharing off may hand off to the installer.
mod cache;
mod github;
mod install;
#[cfg(test)]
mod tests;
mod verification;

pub use github::{check, repository};
pub use install::{TRAY_ONLY, can_restart, finish_if_helper, handoff, idle_handoff, initial};
use serde::Serialize;

pub const DEFAULT_REPO: &str = "alwinpamintuan/cineso";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const PUBLIC_KEY: &str = include_str!("../../resources/update-public.hex");
const MAX: u64 = 100 * 1024 * 1024;
const META_MAX: u64 = 4096;
const APP: &str = "Cineso.exe";
const INDEX: &str = "Cineso.update.json";

#[derive(Default, Clone, Serialize)]
pub struct Status {
    pub busy: bool,
    pub ready: Option<String>,
    pub message: String,
    pub failed: bool,
}

impl Status {
    pub fn error(e: anyhow::Error) -> Self {
        Self {
            failed: true,
            message: e.to_string(),
            ..Default::default()
        }
    }

    fn note(s: &str) -> Self {
        Self {
            message: s.into(),
            ..Default::default()
        }
    }
}
