use super::*;
#[test]
fn shows_across_folders() {
    let tmp = Scratch::new();
    let a = tmp.0.join("TV");
    let b = tmp.0.join("Archive");
    let season = a.join("Severance/Season 02");
    fs::create_dir_all(&season).unwrap();
    fs::create_dir(&b).unwrap();
    let paths = [
        a.to_string_lossy().to_string(),
        b.to_string_lossy().to_string(),
        tmp.0.join("offline").display().to_string(),
    ];
    for (path, content) in [
        (a.join("Severance.S01E01.1080p.mkv"), "first"),
        (b.join("Severance.S01E01.1080p.mkv"), "backup"),
        (b.join("Severance.1x01.2160p.mkv"), "4k"),
        (a.join("Severance.S01E02.mp4"), "second"),
        (season.join("01 - New season.mp4"), "season two"),
        (b.join("Severance.S02E02-E03.mkv"), "double"),
        (a.join("[Group] Severance (2022).S00E01.mkv"), "special"),
        (a.join("A Movie (2025).mkv"), "movie"),
        (a.join("Ignore.S01E01.mp4.partial"), "partial"),
    ] {
        fs::write(path, content).unwrap();
    }
    let mut lib = library::scan_all(paths.iter()).unwrap();
    assert_eq!(lib.unavailable.len(), 1);
    assert_eq!(lib.movies.len(), 2);
    let show = lib
        .movies
        .iter_mut()
        .find(|m| m.kind() == "series")
        .unwrap();
    assert_eq!(show.meta["name"], "Severance");
    assert_eq!(show.episodes().len(), 6);
    let local = show.id.clone();
    show.ids = vec!["tt11280740".into(), "tmdb:95396".into()];
    let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut cfg = config::Settings {
        folder: paths[0].clone(),
        extra: vec![paths[1].clone()],
        ip: "127.0.0.1".into(),
        port: tcp.local_addr().unwrap().port(),
        ..Default::default()
    };
    let base = cfg.base();
    cfg.rows.push(config::Row {
        rule: String::new(),
        id: "archive".into(),
        name: "Box sets".into(),
        kind: "series".into(),
        source: paths[1].clone(),
        sort: "recent".into(),
        enabled: true,
    });
    cfg.validate().unwrap();
    let server = server::Server::serve(
        tcp,
        cfg.clone(),
        Arc::new(std::sync::RwLock::new(Arc::new(lib))),
    )
    .unwrap();
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(4))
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
    assert_eq!(api("manifest")["catalogs"][2]["name"], "Box sets");
    assert_eq!(
        api("catalog/movie/shared")["metas"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        api("catalog/series/shows/search=severance")["metas"][0]["id"],
        local
    );
    assert_eq!(api("catalog/series/archive")["metas"][0]["id"], local);
    let detail = api(&format!("meta/series/{local}"));
    assert_eq!(detail["meta"]["videos"][1]["id"], format!("{local}:1:1"));
    let local_first = api(&format!("stream/series/{local}:1:1"));
    for key in [
        "tt11280740%3A1%3A1",
        "tmdb:95396:1:1",
        "tmdb:series:95396:1:1",
        "series:95396:1:1",
    ] {
        assert_eq!(local_first, api(&format!("stream/series/{key}")));
    }
    let streams = local_first["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 3);
    let mut got = streams
        .iter()
        .map(|v| {
            client
                .get(v["url"].as_str().unwrap())
                .send()
                .unwrap()
                .text()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(got[0], "4k");
    got.sort();
    assert_eq!(got, ["4k", "backup", "first"]);
    for (num, expected) in [
        ("1:2", "second"),
        ("2:1", "season two"),
        ("2:2", "double"),
        ("2:3", "double"),
        ("0:1", "special"),
    ] {
        let data = api(&format!("stream/series/tt11280740:{num}"));
        assert_eq!(data["streams"].as_array().unwrap().len(), 1);
        assert_eq!(
            client
                .get(data["streams"][0]["url"].as_str().unwrap())
                .send()
                .unwrap()
                .text()
                .unwrap(),
            expected
        );
    }
    for bad in [
        "movie/tt11280740",
        "series/tt11280740",
        "series/tt11280740:3:3",
        "series/tt123:1:1",
        "series/tt11280740:1",
    ] {
        assert_eq!(api(&format!("stream/{bad}"))["streams"], json!([]));
    }
    cfg.rows[0].enabled = false;
    cfg.rows.swap(0, 2);
    server.set_rows(cfg.rows);
    assert_eq!(api("manifest")["catalogs"][0]["id"], "archive");
    assert_eq!(api("manifest")["catalogs"].as_array().unwrap().len(), 2);
    server.stop();
}
#[test]
#[ignore]
fn series_live() {
    let tmp = Scratch::new();
    let db = config::open(&tmp.0).unwrap();
    for file in ["Severance.S01E01.mkv", "Severance.S02E01.mkv"] {
        fs::write(tmp.0.join(file), "example").unwrap();
    }
    let mut lib = library::scan(tmp.0.to_str().unwrap()).unwrap();
    let series = &mut lib.movies[0];
    catalog::update(&db, &catalog::client().unwrap(), series).unwrap();
    assert!(series.ids.contains(&"tt11280740".to_string()));
    assert!(series.ids.contains(&"tmdb:95396".to_string()));
    let detail = series.detail();
    assert_eq!(detail["videos"][0]["title"], "Good News About Hell");
    assert_eq!(detail["videos"].as_array().unwrap().len(), 2);
    assert_eq!(detail["videos"][1]["season"], 2);
    assert!(
        detail["poster"]
            .as_str()
            .unwrap()
            .starts_with("https://image.tmdb.org/")
    );
    assert!(!catalog::restore(&db, &tmp.0, series).unwrap());
}

#[test]
fn separate_upgrade() {
    let tmp = Scratch::new();
    let original = config::open(&tmp.0.join("Cineso")).unwrap();
    let old = json!({"folder":"D:/Movies","ip":"192.168.1.9","port":18470,"online":true,"startup":true,"auto_share":true,"key":config::token()});
    original
        .execute("INSERT INTO config VALUES (1,?1)", [old.to_string()])
        .unwrap();
    original
        .execute("INSERT INTO matches VALUES('foo',1,'{}')", [])
        .unwrap();
    let db = config::open(&config::profile(&tmp.0)).unwrap();
    let mut prefs = config::load(&db, &tmp.0).unwrap();
    assert_eq!(prefs.key, old["key"]);
    assert_eq!(prefs.rows.len(), 2);
    assert!(!prefs.auto_share && !prefs.startup);
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM matches", [], |row| row
            .get::<_, usize>(0))
            .unwrap(),
        1
    );
    prefs.extra.push("D:/TV".into());
    prefs.rows.swap(0, 1);
    config::save(&db, &prefs).unwrap();
    let saved = config::load(&db, &tmp.0).unwrap();
    assert_eq!(saved.extra, vec!["D:/TV"]);
    assert_eq!(saved.rows[0].kind, "series");
    assert_eq!(
        original
            .query_row("SELECT prefs FROM config", [], |r| r.get::<_, String>(0))
            .unwrap(),
        old.to_string()
    );
}
