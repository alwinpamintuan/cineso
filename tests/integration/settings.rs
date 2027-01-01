use super::Scratch;
use cineso::{
    config,
    library::{self, catalog},
};
use serde_json::json;
use std::fs;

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
        assert_eq!(movies[0].catalog_id(), "tt1234567");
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
