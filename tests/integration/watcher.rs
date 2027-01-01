use super::Scratch;
use cineso::{
    config,
    library::{self, monitor},
};
use std::{fs, sync::mpsc, time::Duration};

#[test]
fn watcher() {
    let tmp = Scratch::new();
    let folder = tmp.0.join("videos");
    fs::create_dir(&folder).unwrap();
    let cfg = config::Settings {
        folder: folder.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let data: library::Shared = Default::default();
    let (tx, rx) = mpsc::channel();
    let monitor = monitor::Monitor::start(cfg, data.clone(), tmp.0.clone(), move |p| {
        let _ = tx.send(p);
    });
    let wait = |count: usize| loop {
        let state = rx.recv_timeout(Duration::from_secs(6)).unwrap();
        if !state.busy && data.read().unwrap().movies.len() == count {
            assert!(state.watching);
            break;
        }
    };
    wait(0);
    let source = folder.join("One.2025.mkv");
    fs::write(&source, b"hello").unwrap();
    wait(1);
    fs::rename(&source, folder.join("Two.2026.mp4")).unwrap();
    while data.read().unwrap().movies[0].meta["name"] != "Two" {
        wait(1)
    }
    fs::remove_file(folder.join("Two.2026.mp4")).unwrap();
    wait(0);
    drop(monitor);
}
