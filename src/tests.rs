use crate::{catalog, config, library, monitor, server};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};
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
#[test]
fn migration_and_cache() {
    let tmp = Scratch::new();
    let old = tmp.0.join("NuvioShare");
    let cache = old.join("artwork");
    fs::create_dir_all(&cache).unwrap();
    let db = config::open(&tmp.0.join("Cineso")).unwrap();
    let legacy = json!({"folder":"C:\\Example\\Movies","key":"abcdabcdabcdabcdabcdabcdabcdabcd","ip":"127.0.0.1","online":true});
    fs::write(old.join("settings.json"), legacy.to_string()).unwrap();
    let s = config::load(&db, &tmp.0).unwrap();
    assert_eq!(s.key, legacy["key"]);
    assert_eq!(s.port, 18470);
    assert!(!s.auto_share && !s.startup);
    let name = library::digest(r#"["Demo Film", "1992"]"#);
    let path = cache.join(format!("{name}.json"));
    fs::write(
        &path,
        r#"{"name":"Demo Film","_ids":["tt1234567"],"description":"Details"}"#,
    )
    .unwrap();
    fs::write(tmp.0.join("Demo.Film.1992.1080p.mp4"), "content").unwrap();
    for n in 0..2 {
        let mut movies = library::scan(tmp.0.to_str().unwrap()).unwrap().movies;
        assert!(!catalog::restore(&db, &cache, &mut movies[0]).unwrap());
        assert_eq!(movies[0].ids, vec!["tt1234567"]);
        assert_eq!(movies[0].meta["description"], "Details");
        if n == 0 {
            fs::remove_file(&path).unwrap()
        }
    }
}
#[test]
fn updates_reuse_the_same_profile_and_private_url() {
    for preview in [true, false] {
        let temp = Scratch::new();
        let dir = if preview {
            temp.0.join("Cineso3")
        } else {
            temp.0.join("Cineso/Desktop")
        };
        if !preview {
            assert_eq!(config::profile(&temp.0), dir);
        }
        let prefs = config::Settings {
            folder: "D:/Films".into(),
            ip: "127.0.0.1".into(),
            ..Default::default()
        };
        config::save(&config::open(&dir).unwrap(), &prefs).unwrap();
        assert_eq!(config::profile(&temp.0), dir);
        let db = config::open(&config::profile(&temp.0)).unwrap();
        let loaded = config::load(&db, &temp.0).unwrap();
        assert_eq!(loaded.folder, prefs.folder);
        assert_eq!(loaded.base(), prefs.base());
    }
}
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
fn validate_server(lib: library::Library) {
    let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let cfg = config::Settings {
        ip: "127.0.0.1".into(),
        port: tcp.local_addr().unwrap().port(),
        ..Default::default()
    };
    let base = cfg.base();
    let files = lib.movies[0].versions.clone();
    let shared = Arc::new(std::sync::RwLock::new(Arc::new(lib)));
    let srv = server::Server::serve(tcp, cfg.clone(), shared).unwrap();
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let get = |s: &str| client.get(format!("{base}/{s}")).send().unwrap();
    let api = |s: &str| -> Value {
        get(&format!("{s}.json"))
            .error_for_status()
            .unwrap()
            .json()
            .unwrap()
    };
    let manifest = api("manifest");
    assert_eq!(manifest["name"], "Cineso");
    assert_eq!(manifest["id"], "local.nuvio.share");
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(api("manifest")["resources"][2]["idPrefixes"][1], "tt");
    assert_eq!(
        client
            .get(format!("http://127.0.0.1:{}/wrong/manifest.json", cfg.port))
            .send()
            .unwrap()
            .status(),
        404
    );
    assert_eq!(get("play/not-indexed.mkv").status(), 404);
    let cat = api("catalog/movie/shared");
    assert_eq!(cat["metas"].as_array().unwrap().len(), 1);
    let id = cat["metas"][0]["id"].as_str().unwrap();
    assert_eq!(api(&format!("meta/movie/{id}"))["meta"], cat["metas"][0]);
    assert_eq!(api("catalog/movie/shared/skip=1")["metas"], json!([]));
    assert_eq!(api("catalog/movie/shared/search=Avengers%20Doomsday"), cat);
    let listings = api(&format!("stream/movie/{id}"));
    assert_eq!(listings["streams"].as_array().unwrap().len(), files.len());
    for key in [
        "tt21357150",
        "tmdb%3A1003596",
        "tmdb:movie:1003596",
        "movie:1003596",
    ] {
        assert_eq!(api(&format!("stream/movie/{key}")), listings);
    }
    assert_eq!(api("stream/movie/tt0000000")["streams"], json!([]));
    for (index, video) in files.iter().enumerate() {
        let stream = &listings["streams"][index];
        assert_eq!(stream["title"], video.name);
        assert!(
            stream["name"]
                .as_str()
                .unwrap()
                .starts_with(&format!("Cineso  {}", video.quality))
        );
        let url = stream["url"].as_str().unwrap();
        let len = video.size;
        let head = client.head(url).send().unwrap();
        assert_eq!(head.headers()["content-length"], len.to_string());
        let mut file = fs::File::open(&video.path).unwrap();
        for start in [0, (1u64 << 33).min(len - 512), len - 512] {
            let response = client
                .get(url)
                .header("Range", format!("bytes={start}-{}", start + 511))
                .send()
                .unwrap();
            assert_eq!(response.status(), 206);
            assert_eq!(
                response.headers()["content-range"],
                format!("bytes {start}-{}/{len}", start + 511)
            );
            let mut bytes = [0; 512];
            file.seek(SeekFrom::Start(start)).unwrap();
            file.read_exact(&mut bytes).unwrap();
            assert_eq!(response.bytes().unwrap().as_ref(), bytes);
        }
        assert_eq!(
            client
                .get(url)
                .header("Range", "bytes=-512")
                .send()
                .unwrap()
                .bytes()
                .unwrap()
                .len(),
            512
        );
        assert_eq!(
            client
                .get(url)
                .header("Range", "bytes=9-1")
                .send()
                .unwrap()
                .status(),
            416
        );
    }
    srv.stop();
    std::thread::sleep(Duration::from_millis(150));
    assert!(client.get(format!("{base}/manifest.json")).send().is_err());
}
#[test]
fn http() {
    let tmp = Scratch::new();
    for (i, q) in ["2160p", "1080p"].iter().enumerate() {
        fs::write(
            tmp.0.join(format!("Avengers.Doomsday.2026.{q}.mkv")),
            vec![i as u8; 1200],
        )
        .unwrap();
    }
    let mut lib = library::scan(tmp.0.to_str().unwrap()).unwrap();
    lib.movies[0].ids = vec!["tt21357150".into(), "tmdb:1003596".into()];
    validate_server(lib);
}
#[test]
#[ignore]
fn legacy_live() {
    let tmp = Scratch::new();
    let folder = std::env::var("TEST_FOLDER").unwrap();
    let mut lib = library::scan(&folder).unwrap();
    lib.movies.retain(|m| m.meta["name"] == "Avengers Doomsday");
    assert_eq!(lib.movies.len(), 1);
    assert!(lib.movies[0].versions.len() >= 2);
    let cache = PathBuf::from(std::env::var("TEST_CACHE").unwrap());
    let db = config::open(&tmp.0).unwrap();
    assert!(!catalog::restore(&db, &cache, &mut lib.movies[0]).unwrap());
    assert_eq!(lib.movies[0].meta["name"], "Avengers: Doomsday");
    validate_server(lib);
}
#[path = "media_tests.rs"]
mod media_tests;
#[path = "series_tests.rs"]
mod series_tests;
