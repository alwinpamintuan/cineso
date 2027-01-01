//! Scope every request to exactly one library, including assets and captions.
use super::addon;
use crate::{
    config::{Row, Source},
    library::{Library, Movie, digest, personal},
    media::artwork,
};
use axum::{
    http::{StatusCode, header::*},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

pub fn rows() -> Vec<Row> {
    [
        ("albums", "Albums", "series"),
        ("clips", "Videos", "movie"),
        ("favorites", "Favorites", "movie"),
        ("today", "On This Day", "movie"),
        ("reels", "Memory Reels", "movie"),
    ]
    .into_iter()
    .map(|(id, name, kind)| Row {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
        source: String::new(),
        rule: String::new(),
        sort: "recorded".into(),
        enabled: true,
        collection: Default::default(),
    })
    .collect()
}
pub fn includes(row: &Row, m: &Movie, now: &str) -> bool {
    match row.id.as_str() {
        "albums" => m.meta["album"] == true,
        "clips" => m.meta["reel"] != true,
        "favorites" => m.meta["favorite"] == true,
        "today" => {
            m.meta["reel"] != true
                && m.meta["date"]
                    .as_str()
                    .is_some_and(|d| personal::anniversary(d, now))
        }
        "reels" => m.meta["reel"] == true,
        _ => false,
    }
}
pub fn manifest(source: &Source, key: &str, rows: &[Row]) -> Value {
    let mut manifest = addon::manifest(rows);
    manifest["id"] = json!(format!("local.cineso.personal.{}", &digest(key)[..12]));
    manifest["name"] = json!(match source.kind.as_str() {
        "films" => "Cineso Personal Films",
        "memories" => "Cineso Memories",
        _ => "Cineso Videos",
    });
    manifest["description"] = json!("Personal videos from one shared folder.");
    for i in [1, 2] {
        manifest["resources"][i]["idPrefixes"] = json!(["cp_"])
    }
    if !source.search {
        for catalog in manifest["catalogs"].as_array_mut().unwrap() {
            catalog["extra"] = json!([{"name":"skip"}])
        }
    }
    manifest
}

// Rewrite only managed artwork references. A filename is never a URL.
pub fn resolve(value: &mut Value, base: &str) {
    for field in ["poster", "background", "logo", "thumbnail", "seasonPoster"] {
        if let Some(id) = value[field]
            .as_str()
            .and_then(|s| s.strip_prefix("art:"))
            .filter(|id| artwork::valid(id))
        {
            value[field] = json!(format!("{base}/art/{id}"));
        }
    }
    if let Some(items) = value.get_mut("videos").and_then(Value::as_array_mut) {
        for item in items {
            resolve(item, base)
        }
    }
}
pub async fn art(lib: &Library, id: &str, cover: bool) -> Response {
    let target = format!("art:{id}");
    if artwork::valid(id)
        && (cover
            || lib.movies.iter().any(|m| {
                ["poster", "background", "logo"]
                    .iter()
                    .any(|k| m.meta[*k] == target)
            }))
    {
        let dir = lib.artwork.clone();
        let id = id.to_owned();
        if let Ok(Ok((mime, data))) =
            tokio::task::spawn_blocking(move || artwork::read(&dir, &id)).await
        {
            return (
                [(CONTENT_TYPE, mime), (X_CONTENT_TYPE_OPTIONS, "nosniff")],
                data,
            )
                .into_response();
        }
    }
    StatusCode::NOT_FOUND.into_response()
}
