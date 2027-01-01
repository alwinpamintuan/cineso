use super::Scratch;
use cineso::{
    config,
    library::{self, catalog},
    server,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

fn validate_server(lib: library::Library) {
    let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let cfg = config::Settings {
        ip: "127.0.0.1".into(),
        port: tcp.local_addr().unwrap().port(),
        ..Default::default()
    };
    let base = cfg.base();
    let files = lib.movies[0].versions.clone();
    let local = lib.movies[0].id.clone();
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
    assert_eq!(
        manifest["resources"][1]["idPrefixes"],
        json!(["ns_", "tt", "tmdb:"])
    );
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
    assert_eq!(id, "tt21357150");
    assert_eq!(cat["metas"][0]["imdb_id"], id);
    for alias in [
        id,
        &local,
        &files[0].id,
        "tmdb:1003596",
        "tmdb:movie:1003596",
    ] {
        assert_eq!(api(&format!("meta/movie/{alias}"))["meta"], cat["metas"][0]);
    }
    assert_eq!(get("meta/series/tt21357150.json").status(), 404);
    assert_eq!(get("meta/movie/tt0000000.json").status(), 404);
    assert_eq!(api("catalog/movie/shared/skip=1")["metas"], json!([]));
    assert_eq!(api("catalog/movie/shared/search=Avengers%20Doomsday"), cat);
    let listings = api(&format!("stream/movie/{id}"));
    assert_eq!(listings["streams"].as_array().unwrap().len(), files.len());
    for key in [
        local.as_str(),
        files[0].id.as_str(),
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
    lib.movies[0].ids = vec!["tmdb:1003596".into(), "tt21357150".into()];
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
