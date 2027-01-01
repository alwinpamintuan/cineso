//! Exercise the same HTTP IDs Nuvio uses as watch-progress keys.
use super::Scratch;
use cineso::{
    config,
    library::{self, catalog},
    server::Server,
};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    sync::{Arc, RwLock},
    time::Duration,
};

#[test]
fn cached_matches_share_one_row_and_one_progress_key() {
    let tmp = Scratch::new();
    let db = config::open(&tmp.0).unwrap();
    for file in [
        "Title.1999.1080p.mkv",
        "Alternative.1999.2160p.mkv",
        "Show.S01E01.1080p.mkv",
        "OtherName.S01E01.2160p.mkv",
        "OtherName.S02E01.mkv",
    ] {
        fs::write(tmp.0.join(file), "video").unwrap();
    }
    let mut lib = library::scan(tmp.0.to_str().unwrap()).unwrap();
    assert_eq!(lib.movies.len(), 4);
    for movie in &mut lib.movies {
        // Existing manual matches are stored under the local key. Old _ids
        // arrays sorted TMDB before IMDb. No new lookup should be needed.
        let ids = if movie.kind() == "movie" {
            json!(["tmdb:603", "tt0133093"])
        } else {
            json!(["tmdb:95396"])
        };
        let cached = json!({"_ids":ids});
        let local = movie.id.clone();
        db.execute(
            "INSERT INTO matches VALUES (?1,0,?2)",
            [&local, &cached.to_string()],
        )
        .unwrap();
        assert!(!catalog::restore(&db, &tmp.0, movie).unwrap());
        assert!(movie.manual);
        assert_eq!(movie.id, local);
        assert_eq!(movie.meta["id"], local);
    }
    let legacy_shows: Vec<_> = lib
        .movies
        .iter()
        .filter(|m| m.kind() == "series")
        .map(|m| m.id.clone())
        .collect();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let cfg = config::Settings {
        ip: "127.0.0.1".into(),
        port: listener.local_addr().unwrap().port(),
        ..Default::default()
    };
    let base = cfg.base();
    let server = Server::serve(listener, cfg, Arc::new(RwLock::new(Arc::new(lib)))).unwrap();
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let api = |path: &str| -> Value {
        client
            .get(format!("{base}/{path}.json"))
            .send()
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .unwrap()
    };
    for (kind, row, expected) in [
        ("movie", "shared", "tt0133093"),
        ("series", "shows", "tmdb:95396"),
    ] {
        let entries = api(&format!("catalog/{kind}/{row}"));
        let metas = entries["metas"].as_array().unwrap();
        assert_eq!(metas.len(), 1);
        assert_eq!(metas[0]["id"], expected);
        assert_eq!(
            api(&format!("catalog/{kind}/{row}/skip=1"))["metas"],
            json!([])
        );
        let detail = api(&format!("meta/{kind}/{expected}"));
        assert_eq!(detail["meta"]["id"], expected);
    }
    assert_eq!(
        api("stream/movie/tt0133093")["streams"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let show = api("meta/series/tmdb:95396");
    for local in legacy_shows {
        let old = api(&format!("meta/series/{local}"));
        assert_eq!(old["meta"]["id"], show["meta"]["id"]);
        assert_eq!(old["meta"]["videos"], show["meta"]["videos"]);
    }
    let videos = show["meta"]["videos"].as_array().unwrap();
    assert_eq!(videos.len(), 2);
    for (episode, count) in videos.iter().zip([2, 1]) {
        let id = episode["id"].as_str().unwrap();
        assert_eq!(id, format!("tmdb:95396:{}:1", episode["season"]));
        assert_eq!(
            api(&format!("stream/series/{id}"))["streams"]
                .as_array()
                .unwrap()
                .len(),
            count
        );
    }
    server.stop();
}

#[test]
fn unmatched_series_preserves_local_episode_identity() {
    let tmp = Scratch::new();
    fs::write(tmp.0.join("Unknown.S01E02.mkv"), "video").unwrap();
    let lib = library::scan(tmp.0.to_str().unwrap()).unwrap();
    let series = &lib.movies[0];
    let detail = series.detail();
    assert!(series.id.starts_with("ns_"));
    assert_eq!(detail["id"], series.id);
    assert_eq!(detail["videos"][0]["id"], format!("{}:1:2", series.id));
}
