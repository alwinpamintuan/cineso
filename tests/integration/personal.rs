use super::Scratch;
use cineso::{
    config::{self, Settings, Source, backup},
    library::{
        self,
        personal::{Note, anniversary},
    },
    media::{artwork, inspection, reels},
    server::Server,
};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    sync::{Arc, RwLock, atomic::AtomicBool},
};

#[test]
fn scoped_links_protect_every_route_and_preserve_episode_ids() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    let db = config::open(dir).unwrap();
    let make = |name: &str| {
        let p = dir.join(name);
        fs::create_dir(&p).unwrap();
        p.to_string_lossy().into_owned()
    };
    let main = make("Public");
    let family = make("Family");
    let films = make("Films");
    let offline = make("Unshared");
    fs::write(dir.join("Public/Ordinary.2020.mkv"), "public").unwrap();
    for name in ["Films", "Family", "Unshared"] {
        fs::write(dir.join(name).join("Birthday.S01E01.20190108.mp4"), name).unwrap();
    }
    fs::write(
        dir.join("Family/Birthday.S01E01.20190108.en.srt"),
        "captions",
    )
    .unwrap();
    let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut s = Settings {
        folder: main,
        extra: vec![family.clone(), films.clone(), offline.clone()],
        ip: "127.0.0.1".into(),
        port: tcp.local_addr().unwrap().port(),
        online: true,
        ..Default::default()
    };
    for (p, k, share) in [
        (&family, "memories", true),
        (&films, "films", true),
        (&offline, "videos", false),
    ] {
        s.sources.insert(
            p.clone(),
            Source {
                kind: k.into(),
                share,
                search: k == "films",
                ..Default::default()
            },
        );
    }
    s.grant(&Settings::default(), None);
    let base = s.base();
    let private = s.private_base(&family).unwrap();
    let other = s.private_base(&films).unwrap();
    assert!(s.private_base(&offline).is_none());
    assert!(!s.public().to_string().contains(&s.links[&family]));
    let build = || library::local(&s, &db, dir).unwrap();
    let first = build();
    let clip = first.private[&family]
        .movies
        .iter()
        .find(|m| m.kind() == "movie")
        .unwrap();
    assert_eq!(clip.meta["date"], "2019-01-08");
    assert!(anniversary("2019-01-08", "2024-01-08"));
    assert!(!anniversary("2024-01-08", "2024-01-08"));
    let art = dir.join("artwork");
    let cover = artwork::custom(&art, b"\xff\xd8\xffcover").unwrap();
    let note = Note {
        cover: cover.clone(),
        title: "Cake".into(),
        favorite: true,
        ..Default::default()
    };
    note.put(&db, &clip.id).unwrap();
    let id = clip.id.clone();
    let sub = clip.versions[0].subtitles[0].id.clone();
    let album = first.private[&family]
        .movies
        .iter()
        .find(|m| m.kind() == "series")
        .unwrap()
        .id
        .clone();
    fs::write(dir.join("Family/A.20190108.mp4"), "earlier").unwrap();
    let all = build();
    assert_eq!(all.movies.len(), 1);
    assert!(
        all.private
            .values()
            .flat_map(|l| l.movies.iter())
            .all(|m| m.query.is_none() && m.ids.is_empty())
    );
    assert_eq!(all.item(&album).unwrap().episodes()[0]["title"], "Cake");
    let server = Server::serve(tcp, s.clone(), Arc::new(RwLock::new(Arc::new(all)))).unwrap();
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .build()
        .unwrap();
    let get = |base: &str, path: &str| client.get(format!("{base}/{path}")).send().unwrap();
    let api = |base: &str, path: &str| {
        get(base, path)
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .unwrap()
    };
    for url in [&base, &other] {
        for path in [
            format!("meta/movie/{id}.json"),
            format!("meta/series/{album}.json"),
            format!("play/{id}.mp4"),
            format!("captions/{sub}.srt"),
            format!("art/{}", &cover[4..]),
        ] {
            assert_eq!(get(url, &path).status(), 404, "{path}");
        }
        assert_eq!(
            api(url, &format!("stream/movie/{id}.json"))["streams"],
            json!([])
        );
    }
    assert_eq!(
        api(&private, "catalog/movie/clips/search=Cake.json")["metas"],
        json!([])
    );
    assert_eq!(
        api(&other, "catalog/movie/clips/search=Birthday.json")["metas"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let poster = api(&private, "catalog/movie/favorites.json")["metas"][0]["poster"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(poster.starts_with(&private));
    assert_eq!(
        client.get(poster).send().unwrap().bytes().unwrap().as_ref(),
        b"\xff\xd8\xffcover"
    );
    let stream = api(&private, &format!("stream/series/{album}:1:1.json"));
    assert_eq!(
        stream["streams"][0]["url"],
        format!("{private}/play/{id}.mp4")
    );
    assert_eq!(
        get(&private, &format!("play/{id}.mp4")).text().unwrap(),
        "Family"
    );
    assert_eq!(
        get(&private, &format!("captions/{sub}.srt"))
            .text()
            .unwrap(),
        "captions"
    );
    assert!(server.stop().finished.is_empty());
    let backup = dir.join("library.json");
    backup::export(&db, &s, &art, &backup).unwrap();
    let raw = fs::read_to_string(&backup).unwrap();
    assert!(!raw.contains(&s.key) && !raw.contains(&s.links[&family]));
    let restored = backup::restore(&db, &s, &art, &backup).unwrap();
    assert!(
        !restored.online
            && !restored.auto_share
            && restored.links.is_empty()
            && restored.key != s.key
    );
    assert_eq!(Note::get(&db, &id).unwrap().title, "Cake");
    let single = dir.join("title.json");
    backup::export_note(note, &art, &single).unwrap();
    assert_eq!(backup::import_note(&art, &single).unwrap().cover, cover);
    let mut rotated = s.clone();
    rotated.grant(&s, Some(&family));
    assert_ne!(rotated.private_base(&family).unwrap(), private);
    assert_eq!(rotated.private_base(&films).unwrap(), other);
}

#[test]
fn editions_anime_and_language_only_subtitles() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::create_dir(dir.join("Anime")).unwrap();
    fs::create_dir(dir.join("Anime/Subs")).unwrap();
    fs::create_dir(dir.join("Movies")).unwrap();
    for f in [
        "Movies/North.2020.Extended.Cut.2160p.mkv",
        "Movies/North.2020.Theatrical.1080p.mp4",
        "Movies/North.2020.Trailer.mp4",
        "Anime/Series - 014 [720p].mkv",
        "Anime/Subs/english.srt",
    ] {
        fs::write(dir.join(f), "test").unwrap();
    }
    let anime = dir.join("Anime").to_string_lossy().into_owned();
    let mut s = Settings {
        folder: dir.join("Movies").to_string_lossy().into_owned(),
        extra: vec![anime.clone()],
        ..Default::default()
    };
    s.sources.insert(
        anime,
        Source {
            kind: "anime".into(),
            seasons: vec![12],
            ..Default::default()
        },
    );
    let db = config::open(dir).unwrap();
    let l = library::local(&s, &db, dir).unwrap();
    assert_eq!(l.movies.len(), 3);
    let film = l.movies.iter().find(|m| m.versions.len() == 2).unwrap();
    assert_eq!(film.versions[0].edition, "Extended Cut");
    assert_eq!(film.versions[1].edition, "Theatrical");
    let show = l.movies.iter().find(|m| m.kind() == "series").unwrap();
    assert_eq!(show.versions[0].episodes, vec![(2, 2)]);
    assert_eq!(show.versions[0].subtitles[0].lang, "eng");
}

#[test]
#[ignore = "Requires FFmpeg, FFprobe and the synthetic two-clip fixture described in docs/development.md"]
fn render_reel() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    let db = config::open(dir).unwrap();
    inspection::init(&db).unwrap();
    let path = std::env::var("CINESO_CLIPS").unwrap();
    let mut s = Settings {
        folder: path.clone(),
        ..Default::default()
    };
    s.sources.insert(
        path.clone(),
        Source {
            kind: "memories".into(),
            ..Default::default()
        },
    );
    let mut l = library::local(&s, &db, dir).unwrap();
    let lib = l.private.get_mut(&path).unwrap();
    let probe = inspection::probe_path().unwrap();
    let mut raw = library::Library::default();
    for mut m in lib.movies.drain(..).filter(|m| m.kind() == "movie") {
        let clip = &mut m.versions[0];
        inspection::update(&db, &probe, clip).unwrap();
        let info = clip.media.as_ref().unwrap();
        assert!(info.recorded.starts_with("2019-01-08"));
        assert_eq!(info.portrait, clip.name == "Walk.mp4");
        let frame = artwork::frame(&dir.join("artwork"), clip, 350).unwrap();
        assert!(
            artwork::read(&dir.join("artwork"), &frame[4..])
                .unwrap()
                .1
                .len()
                > 500
        );
        artwork::cache(&dir.join("artwork"), &mut m, None, true).unwrap();
        raw.movies.push(m)
    }
    let all = library::personal::snapshot(raw, &s, &db, dir).unwrap();
    let album = all.private[&path]
        .movies
        .iter()
        .find(|m| m.kind() == "series")
        .unwrap();
    assert_eq!(album.versions[0].name, "Intro.mp4");
    reels::create(dir, album, &AtomicBool::new(false), |_| {}).unwrap();
    let mut reel = reels::existing(dir, album).unwrap();
    let result = &mut reel.versions[0];
    inspection::update(&db, &probe, result).unwrap();
    let info = result.media.as_ref().unwrap();
    assert!((2.5..3.0).contains(&info.duration));
    assert_eq!((info.width, info.height), (1280, 720));
    assert_eq!(info.audio.len(), 1);
}

#[test]
fn legacy_preferences_and_failed_restore_preserve_current_library() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    let db = config::open(dir).unwrap();
    let old = Settings {
        folder: dir.join("movies").to_string_lossy().into_owned(),
        startup: true,
        auto_share: true,
        ..Default::default()
    };
    let mut original = serde_json::to_value(&old).unwrap();
    original.as_object_mut().unwrap().remove("sources");
    original.as_object_mut().unwrap().remove("links");
    db.execute("INSERT INTO config VALUES(1,?1)", [original.to_string()])
        .unwrap();
    let s = config::load(&db, dir).unwrap();
    assert_eq!(s.base(), old.base());
    assert!(s.startup && s.auto_share && s.sources.is_empty() && s.links.is_empty());
    let file = dir.join("library.json");
    let art = dir.join("art");
    let note = Note {
        title: "Keep me".into(),
        ..Default::default()
    };
    note.put(&db, "old").unwrap();
    backup::export(&db, &s, &art, &file).unwrap();
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    data["matches"] = json!([["invalid", 1, "not JSON"]]);
    fs::write(&file, data.to_string()).unwrap();
    assert!(backup::restore(&db, &s, &art, &file).is_err());
    assert_eq!(Note::get(&db, "old").unwrap().title, "Keep me");
    assert_eq!(config::load(&db, dir).unwrap().key, old.key);
}

#[test]
#[ignore = "Requires public catalog artwork"]
fn offline_poster_cache() {
    let scratch = Scratch::new();
    let dir = &scratch.0;
    fs::write(dir.join("The Matrix.1999.mp4"), "movie").unwrap();
    let client = library::catalog::client().unwrap();
    let candidates = library::catalog::candidates("The Matrix", "movie").unwrap();
    let mut movie = library::scan(dir.to_str().unwrap())
        .unwrap()
        .movies
        .remove(0);
    movie.meta["poster"] = candidates
        .iter()
        .find(|m| m["name"] == "The Matrix")
        .unwrap()["poster"]
        .clone();
    let mut cold = movie.clone();
    assert!(!artwork::cache(dir, &mut movie, Some(&client), true).unwrap());
    assert!(!artwork::cache(dir, &mut cold, None, false).unwrap());
    let image = cold.meta["poster"].as_str().unwrap();
    assert!(image.starts_with("art:") && artwork::read(dir, &image[4..]).unwrap().1.len() > 500);
}
