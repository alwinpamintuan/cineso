use super::*;
use crate::{
    health,
    inspection::{self, Media},
};
use std::sync::{RwLock, atomic::AtomicBool};

fn measured(transfer: &str, side: &str) -> Media {
    inspection::parse(&json!({"streams":[
        {"codec_type":"video","codec_name":"mjpeg","width":4096,"height":4096,"disposition":{"attached_pic":1}},
        {"codec_type":"video","codec_name":"hevc","width":3840,"height":1608,
         "pix_fmt":"yuv420p10le","avg_frame_rate":"24000/1001","color_transfer":transfer,
         "side_data_list":[{"side_data_type":side}]},
        {"codec_type":"audio","codec_name":"aac","channels":2,"tags":{"language":"jpn"}},
        {"codec_type":"audio","codec_name":"eac3","channel_layout":"5.1(side)","tags":{"language":"eng"},"disposition":{"default":1}},
        {"codec_type":"subtitle","codec_name":"subrip","disposition":{"forced":1}}
    ],"format":{"duration":"600.123","bit_rate":"20750000"}})).unwrap()
}
#[test]
fn transfer_functions_and_track_selection() {
    let media = measured("bt709", "");
    assert_eq!(media.quality(), "2160p");
    assert_eq!(media.bits, 10);
    assert_eq!(media.range, "SDR");
    assert!(!media.hdr());
    assert_eq!(media.mbps, 20.75);
    assert!(media.summary().contains("3840×1608"));
    assert!(media.summary().contains("23.976 fps"));
    assert!(media.summary().contains("E-AC-3 5.1 ENG  /  AAC 2 ch JPN"));
    assert!(media.embedded[0].forced);
    for (transfer, side, range) in [
        ("smpte2084", "DOVI configuration record", "Dolby Vision"),
        ("smpte2084", "", "HDR (PQ)"),
        ("arib-std-b67", "", "HLG"),
        (
            "smpte2084",
            "HDR Dynamic Metadata SMPTE2094-40 (HDR10+)",
            "HDR10+",
        ),
        ("unknown", "", ""),
    ] {
        let m = measured(transfer, side);
        assert_eq!(m.range, range);
        assert_eq!(m.hdr(), !range.is_empty());
    }
    assert!(inspection::parse(&json!({"streams":[{"codec_type":"audio"}]})).is_err());
}
#[test]
fn smart_catalog_and_episode_subtitles() {
    let tmp = Scratch::new();
    let sub = tmp.0.join("Subs");
    fs::create_dir(&sub).unwrap();
    for file in [
        "North.S01E02.1080p.mkv",
        "North.S01E02.mkv",
        "North.S01E03.mkv",
        "Other.S01E01.mkv",
    ] {
        fs::write(tmp.0.join(file), "episode").unwrap();
    }
    let srt = "1\n00:00:00,000 --> 00:00:01,000\nCaption";
    let bytes: Vec<u8> = std::iter::once(0xfeff)
        .chain(srt.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    fs::write(tmp.0.join("North.S01E02.1080p.en.forced.srt"), bytes).unwrap();
    fs::write(sub.join("North.S01E02.1080p.ja.ass"), "[Script Info]").unwrap();
    fs::write(sub.join("Unrelated.en.srt"), "ignored").unwrap();
    let folder = tmp.0.display().to_string();
    let mut lib = library::scan(&folder).unwrap();
    let show = lib
        .movies
        .iter_mut()
        .find(|m| m.meta["name"] == "North")
        .unwrap();
    show.ids = vec!["tt9999999".into(), "tmdb:951".into()];
    show.meta["genres"] = json!(["Animation"]);
    show.meta["country"] = json!("Japan");
    let file = show
        .versions
        .iter_mut()
        .find(|v| v.name.contains("1080p"))
        .unwrap();
    let m = measured("smpte2084", "DOVI configuration record");
    file.quality = m.quality();
    file.media = Some(m);
    file.added = inspection::now();
    assert_eq!(file.subtitles.len(), 2);
    assert_eq!(
        show.versions
            .iter()
            .map(|v| v.subtitles.len())
            .sum::<usize>(),
        2
    );
    let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut cfg = config::Settings {
        ip: "127.0.0.1".into(),
        folder,
        port: tcp.local_addr().unwrap().port(),
        ..Default::default()
    };
    for rule in health::RULES {
        let mut row = cfg.rows[1].clone();
        row.id = rule.into();
        row.rule = rule.into();
        row.sort = "added".into();
        cfg.rows.push(row)
    }
    cfg.validate().unwrap();
    let base = cfg.base();
    let server = server::Server::serve(tcp, cfg, Arc::new(RwLock::new(Arc::new(lib)))).unwrap();
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .no_proxy()
        .build()
        .unwrap();
    let get = |url: &str| client.get(url).send().unwrap();
    let api = |path: &str| -> Value {
        get(&format!("{base}/{path}.json"))
            .error_for_status()
            .unwrap()
            .json()
            .unwrap()
    };
    for rule in health::RULES {
        let cat = api(&format!("catalog/series/{rule}"));
        assert_eq!(cat["metas"].as_array().unwrap().len(), 1, "{rule}");
        assert_eq!(cat["metas"][0]["name"], "North");
    }
    let streams = api("stream/series/tt9999999:1:2");
    assert_eq!(streams, api("stream/series/tmdb:951:1:2"));
    let first = &streams["streams"][0];
    assert_eq!(first["name"], "Cineso  2160p  Dolby Vision");
    let description = first["description"].as_str().unwrap();
    for part in [
        "3840×1608",
        "HEVC",
        "10-bit",
        "23.976 fps",
        "20.8 Mbps",
        "E-AC-3 5.1 ENG",
        "3 subtitle tracks",
    ] {
        assert!(description.contains(part), "{description} missing {part}");
    }
    assert_eq!(first["subtitles"].as_array().unwrap().len(), 2);
    assert_eq!(streams["streams"][1]["subtitles"], json!([]));
    assert_eq!(
        api("stream/series/tt9999999:1:3")["streams"][0]["subtitles"],
        json!([])
    );
    for sub in first["subtitles"].as_array().unwrap() {
        let url = sub["url"].as_str().unwrap();
        assert!(!url.contains("North"));
        let r = get(url);
        assert_eq!(r.status(), 200);
        assert_eq!(r.headers()["x-content-type-options"], "nosniff");
        if sub["lang"] == "eng" {
            assert_eq!(r.headers()["content-type"], "application/x-subrip");
            assert_eq!(r.text().unwrap(), srt);
            assert!(sub["label"].as_str().unwrap().contains("forced"));
            assert_eq!(get(&url.replace(".srt", ".ass")).status(), 404);
        } else {
            assert_eq!(sub["lang"], "jpn");
            assert_eq!(r.text().unwrap(), "[Script Info]");
        }
        let (host, _) = base.rsplit_once('/').unwrap();
        assert_eq!(
            get(&url.replace(&base, &format!("{host}/wrong"))).status(),
            404
        );
    }
    server.stop();
}
#[test]
fn gaps_and_smart_rules_are_conservative() {
    let tmp = Scratch::new();
    for code in ["S01E01", "S01E04-E05", "S00E03"] {
        fs::write(tmp.0.join(format!("Show.{code}.mkv")), "demo").unwrap();
    }
    let mut lib = library::scan(tmp.0.to_str().unwrap()).unwrap();
    let m = &mut lib.movies[0];
    assert_eq!(health::gaps(m), ["S01E02", "S01E03"]);
    m.episode_info = vec![
        json!({"season":1,"episode":2,"released":"2001-01-05T12:00:00Z"}),
        json!({"season":1,"episode":3,"released":"2999-01-05"}),
        json!({"season":2,"episode":1,"released":"2001-01-05"}),
    ];
    assert_eq!(health::gaps(m), ["S01E02"]);
    let mut v = m.versions[0].clone();
    v.media = Some(measured("bt709", ""));
    v.added = inspection::now() - 31 * 86400;
    for rule in health::RULES {
        assert!(!health::matches_rule(rule, m, &v), "{rule}");
    }
    let mut row = config::Settings::default().rows.remove(1);
    row.rule = "hdr4k".into();
    v.media = Some(measured("smpte2084", ""));
    assert!(health::accepts(&row, m, &v));
    row.source = "Other folder".into();
    assert!(!health::accepts(&row, m, &v));
}
#[test]
fn byte_comparison_is_read_only_and_cancellable() {
    let tmp = Scratch::new();
    for (name, data) in [("One", "abc"), ("Two", "abc"), ("Three", "xyz")] {
        fs::write(tmp.0.join(format!("{name}.mkv")), data).unwrap();
    }
    let lib = library::scan(tmp.0.to_str().unwrap()).unwrap();
    let find = |name: &str| {
        lib.movies
            .iter()
            .flat_map(|m| &m.versions)
            .find(|v| v.name.starts_with(name))
            .unwrap()
    };
    let (a, b, c) = (find("One"), find("Two"), find("Three"));
    assert_eq!(health::candidates(&lib).len(), 1);
    assert!(health::identical(a, b, &AtomicBool::new(false)).unwrap());
    assert!(!health::identical(a, c, &AtomicBool::new(false)).unwrap());
    assert!(health::identical(a, b, &AtomicBool::new(true)).is_err());
    assert_eq!(fs::read(&b.path).unwrap(), b"abc");
    fs::write(&b.path, "changed").unwrap();
    assert!(health::identical(a, b, &AtomicBool::new(false)).is_err());
}
#[test]
fn import_custom_rows_from_v2() {
    let tmp = Scratch::new();
    let legacy = config::open(&tmp.0.join("Cineso2")).unwrap();
    let prefs = config::Settings::default();
    let mut raw = json!(prefs);
    raw["rows"][0]["name"] = json!("My shelf");
    raw["rows"][0].as_object_mut().unwrap().remove("rule");
    legacy
        .execute("INSERT INTO config VALUES(1,?1)", [raw.to_string()])
        .unwrap();
    let db = config::open(&config::profile(&tmp.0)).unwrap();
    let next = config::load(&db, &tmp.0).unwrap();
    assert_eq!(next.key, prefs.key);
    assert_eq!(next.rows[0].name, "My shelf");
    assert_eq!(next.rows[0].rule, "");
}
#[test]
#[ignore]
fn live_probe_and_cache() {
    let tmp = Scratch::new();
    let db = config::open(&tmp.0).unwrap();
    inspection::init(&db).unwrap();
    let folder = std::env::var("TEST_FOLDER").unwrap();
    let exe = inspection::probe_path().expect("Install FFprobe");
    let mut lib = library::scan(&folder).unwrap();
    let mut count = 0;
    for v in lib.movies.iter_mut().flat_map(|m| &mut m.versions) {
        assert!(inspection::restore(&db, v).unwrap());
        inspection::update(&db, &exe, v).unwrap();
        let media = v.media.take().unwrap();
        assert!(media.width > 0 && media.height > 0 && media.mbps > 0.0);
        assert!(!inspection::restore(&db, v).unwrap());
        assert_eq!(v.media.as_ref().unwrap().summary(), media.summary());
        let stream = server::stream(v, "http://127.0.0.1", false);
        assert!(
            stream["description"]
                .as_str()
                .unwrap()
                .starts_with(&media.summary())
        );
        let mut modified = v.clone();
        modified.stamp += 1;
        assert!(inspection::restore(&db, &mut modified).unwrap());
        count += 1;
    }
    assert!(count > 0);
}
