//! Cross-module tests run against the same library as the Windows binary.
mod collections;
mod identity;
mod media;
mod parallel;
mod personal;
mod playback;
mod series;
mod settings;
mod watcher;

use cineso::config;
use std::{fs, path::PathBuf};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("cineso-test-{}", config::token()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
