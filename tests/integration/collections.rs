use super::Scratch;
use cineso::{
    config::{
        self, Filter, Preference, Row, Settings, Source, backup,
        collections::{export, import},
    },
    library::{
        self,
        collections::{preview, priority},
    },
    media::{
        artwork,
        inspection::{Media, Track},
    },
    server::Server,
};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    sync::{Arc, RwLock},
};

fn condition(field: &str, op: &str, value: &str) -> Filter {
    Filter {
        field: field.into(),
        op: op.into(),
        value: value.into(),
    }
}
fn smart() -> Row {
    let mut r = Row::new("late", "After dark", "movie");
    r.collection.mode = "smart".into();
    r
}
#[test]
fn rules_require_one_copy_and_one_matching_audio_track() {
    let tmp = Scratch::new();
    for n in [
        "North.2025.2160p.mkv",
        "North.2025.1080p.mp4",
        "Unknown.2021.mp4",
    ] {
        fs::write(tmp.0.join(n), b"clip").unwrap();
    }
    let mut l = library::scan(tmp.0.to_str().unwrap()).unwrap();
    let north = &mut l.movies[0];
    assert_eq!(north.versions.len(), 2);
    north.meta["genres"] = json!(["Drama", "Action"]);
    for v in &mut north.versions {
        v.added = 1_704_067_200;
        v.media = Some(Media {
            range: if v.quality == "2160p" {
                "SDR"
            } else {
                "Dolby Vision"
            }
            .into(),
            duration: 5399.0,
            audio: vec![
                Track {
                    codec: "TrueHD Atmos".into(),
                    language: "JPN".into(),
                    ..Default::default()
                },
                Track {
                    codec: "AAC".into(),
                    language: "ENG".into(),
                    ..Default::default()
                },
            ],
            embedded: vec![Track {
                language: "FRA".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
    }
    let mut r = smart();
    r.source = tmp.0.to_string_lossy().into_owned();
    r.collection.filters = vec![
        condition("quality", "min", "2160"),
        condition("range", "eq", "HDR"),
        condition("genre", "eq", "Drama"),
        condition("minutes", "under", "90"),
        condition("year", "eq", "2025"),
        condition("added", "from", "2024-01-01"),
        condition("added", "until", "2024-01-01"),
        condition("modified", "days", "3"),
        condition("subtitles", "eq", "French"),
    ];
    r.validate_collection().unwrap();
    assert!(preview(&r, &l).is_empty());
    l.movies[0].versions[0].media.as_mut().unwrap().range = "HDR10+".into();
    assert_eq!(preview(&r, &l).len(), 1);
    r.collection.filters.extend([
        condition("audio", "eq", "Atmos"),
        condition("language", "eq", "English"),
    ]);
    assert!(preview(&r, &l).is_empty());
    r.collection.filters.last_mut().unwrap().value = "Japanese".into();
    assert_eq!(preview(&r, &l).len(), 1);
    l.movies[0].versions[0].media.as_mut().unwrap().duration = 5400.;
    assert!(preview(&r, &l).is_empty());
    r.collection.any = true;
    assert_eq!(preview(&r, &l).len(), 2); // Both files were modified today.
    r.source = "other".into();
    assert!(preview(&r, &l).is_empty());
    r.collection
        .filters
        .push(condition("episodes", "eq", "complete"));
    assert!(r.validate_collection().is_err());
}

#[test]
fn completeness_merges_aliases_and_respects_the_selected_folder() {
    let tmp = Scratch::new();
    let mut paths = vec![];
    for (dir, name) in [
        ("TV", "River.S01E01.mkv"),
        ("Archive", "River UK.S01E02.mp4"),
    ] {
        let folder = tmp.0.join(dir);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join(name), b"episode").unwrap();
        paths.push(folder.to_string_lossy().into_owned());
    }
    let mut lib = library::scan_all(paths.iter()).unwrap();
    for m in &mut lib.movies {
        m.ids.push("tt12345".into());
        m.episode_info = vec![
            json!({"season":1,"episode":1,"released":"2024-01-01"}),
            json!({"season":1,"episode":2,"released":"2024-01-07"}),
            json!({"season":1,"episode":3,"released":"2099-01-01"}),
        ];
    }
    let mut r = smart();
    r.kind = "series".into();
    r.collection
        .filters
        .push(condition("episodes", "eq", "complete"));
    assert_eq!(preview(&r, &lib).len(), 1);
    r.source = paths[0].clone();
    assert!(preview(&r, &lib).is_empty());
    r.collection.filters[0].value = "missing".into();
    assert_eq!(preview(&r, &lib).len(), 1);
}

#[test]
fn portable_definitions_are_scoped_and_contain_no_paths_or_art() {
    let tmp = Scratch::new();
    let path = tmp.0.join("collection.json");
    let mut r = smart();
    r.source = r"\\NAS\Private\Films".into();
    r.collection.art = format!("art:{}", "a".repeat(64));
    r.collection
        .filters
        .push(condition("genre", "eq", "Comedy"));
    export(&r, &path).unwrap();
    assert!(export(&r, &path).is_err());
    let raw = fs::read_to_string(&path).unwrap();
    for key in ["NAS", "Films", "art:", "manifest.json", "source", "enabled"] {
        assert!(!raw.contains(key))
    }
    let (imported, scope) = import(&path).unwrap();
    assert_eq!(scope, "folder");
    assert!(imported.source.is_empty() && !imported.enabled && imported.id != r.id);
    assert_eq!(imported.collection.filters, r.collection.filters);
    let mut edit: Value = serde_json::from_str(&raw).unwrap();
    edit["key"] = json!(config::token());
    fs::write(&path, edit.to_string()).unwrap();
    assert!(import(&path).is_err());
    r.name = "http://localhost/manifest.json".into();
    assert!(export(&r, &tmp.0.join("blocked.json")).is_err());
    let old:Row=serde_json::from_value(json!({"id":"archive","name":"Classics","source":"","kind":"movie","enabled":true,"rule":"new","sort":"title"})).unwrap();
    old.validate_collection().unwrap();
    assert!(old.collection.mode.is_empty());
}

#[test]
fn private_art_manual_order_and_stream_preferences_work_over_http() {
    let tmp = Scratch::new();
    let dir = &tmp.0;
    let db = config::open(dir).unwrap();
    let path = |name: &str| {
        let p = dir.join(name);
        fs::create_dir(&p).unwrap();
        p.to_string_lossy().into_owned()
    };
    let movies = path("Movies");
    let family = path("Memories");
    let other = path("Other");
    for f in [
        "Movies/Alpha.2020.1080p.mp4",
        "Movies/Alpha.2020.2160p.mp4",
        "Movies/Zebra.2023.mp4",
        "Memories/Beach.2024-06-18.mp4",
        "Other/Unrelated.mp4",
    ] {
        fs::write(dir.join(f), f).unwrap();
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut s = Settings {
        ip: "127.0.0.1".into(),
        port: listener.local_addr().unwrap().port(),
        folder: movies,
        extra: vec![family.clone(), other.clone()],
        ..Default::default()
    };
    for p in [&family, &other] {
        s.sources.insert(
            p.clone(),
            Source {
                kind: "films".into(),
                share: true,
                ..Default::default()
            },
        );
    }
    s.grant(&Settings::default(), None);
    let mut lib = library::local(&s, &db, dir).unwrap();
    lib.movies[0].ids = vec!["tt0001".into()];
    let mut row = Row::new("cinema", "Weekend", "movie");
    row.collection.mode = "picks".into();
    row.sort = "manual".into();
    row.collection.picks = vec![lib.movies[1].id.clone(), "tt0001".into()];
    let mut home = smart();
    home.source = family.clone();
    home.collection.personal = true;
    home.collection
        .filters
        .push(condition("recorded", "from", "2024-01-01"));
    let art = dir.join("artwork");
    home.collection.art = artwork::custom(&art, b"\xff\xd8\xfftest").unwrap();
    assert_eq!(preview(&home, &lib).len(), 1);
    s.rows.insert(0, row);
    s.rows.push(home.clone());
    s.validate().unwrap();
    let file = dir.join("backup.json");
    s.preference = Preference::Hd;
    backup::export(&db, &s, &art, &file).unwrap();
    let restore = backup::restore(&db, &Settings::default(), &dir.join("new"), &file).unwrap();
    assert_eq!(restore.preference, Preference::Hd);
    assert!(restore.rows == s.rows);
    assert!(artwork::read(&dir.join("new"), &home.collection.art[4..]).is_ok());
    let mut broken = s.clone();
    broken.rows.last_mut().unwrap().collection.personal = false;
    assert!(broken.validate().is_err());
    let private = s.private_base(&family).unwrap();
    let second = s.private_base(&other).unwrap();
    let base = s.base();
    let files = &lib.movies[0].versions;
    assert!(priority(Preference::Best, &files[0]) < priority(Preference::Best, &files[1]));
    assert!(priority(Preference::Hd, &files[0]) > priority(Preference::Hd, &files[1]));
    let server = Server::serve(listener, s.clone(), Arc::new(RwLock::new(Arc::new(lib)))).unwrap();
    let http = reqwest::blocking::Client::builder()
        .no_proxy()
        .build()
        .unwrap();
    let get = |link: &str, path: &str| http.get(format!("{link}/{path}")).send().unwrap();
    let api = |link: &str, path: &str| {
        get(link, path)
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .unwrap()
    };
    assert_eq!(api(&base, "manifest.json")["catalogs"][0]["id"], "cinema");
    assert_eq!(
        api(&base, "catalog/movie/cinema.json")["metas"][0]["name"],
        "Zebra"
    );
    assert_eq!(
        api(&base, "catalog/movie/cinema/skip=1.json")["metas"][0]["id"],
        "tt0001"
    );
    let streams = api(&base, "stream/movie/tt0001.json");
    assert_eq!(streams["streams"].as_array().unwrap().len(), 2);
    assert!(
        streams["streams"][0]["name"]
            .as_str()
            .unwrap()
            .contains("1080p")
    );
    server.set_preference(Preference::Best);
    assert!(
        api(&base, "stream/movie/tt0001.json")["streams"][0]["name"]
            .as_str()
            .unwrap()
            .contains("2160p")
    );
    let private_manifest = api(&private, "manifest.json");
    let cover = private_manifest["catalogs"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["poster"]
        .as_str()
        .unwrap();
    assert!(cover.starts_with(&private));
    assert!(http.get(cover).send().unwrap().status().is_success());
    for root in [&base, &second] {
        assert!(
            !api(root, "manifest.json")
                .to_string()
                .contains("After dark")
        );
        assert_eq!(get(root, "catalog/movie/late.json").status(), 404);
        assert_eq!(
            get(root, &format!("art/{}", &home.collection.art[4..])).status(),
            404
        );
    }
    assert_eq!(
        api(&private, "catalog/movie/late.json")["metas"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        api(&private, "catalog/movie/late/search=Beach.json")["metas"],
        json!([])
    );
    s.rows.last_mut().unwrap().enabled = false;
    server.set_rows(s.rows);
    assert_eq!(get(&private, "catalog/movie/late.json").status(), 404);
    assert_eq!(http.get(cover).send().unwrap().status(), 404);
    server.stop();
}
