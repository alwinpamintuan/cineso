use super::{
    ContextData,
    addon::{manifest, stream, stream_key, title_key},
    playback::play,
    private,
};
use crate::{
    config::{Preference, Row},
    library::{Library, collections, norm},
    media::subtitles,
};
use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, Method, StatusCode, Uri, header::*},
    response::{IntoResponse, Response},
};
use serde_json::json;
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

fn cors(mut r: Response) -> Response {
    for (header, value) in [
        (ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (ACCESS_CONTROL_ALLOW_METHODS, "GET, HEAD, OPTIONS"),
        (ACCESS_CONTROL_ALLOW_HEADERS, "Range, Content-Type"),
        (
            ACCESS_CONTROL_EXPOSE_HEADERS,
            "Content-Length, Content-Range, Accept-Ranges",
        ),
        (CACHE_CONTROL, "private, no-store"),
    ] {
        r.headers_mut().insert(header, value.parse().unwrap());
    }
    r
}

pub(super) async fn options() -> Response {
    cors(StatusCode::NO_CONTENT.into_response())
}

pub(super) async fn request(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    State(ctx): State<Arc<ContextData>>,
    Path(route): Path<String>,
    method: Method,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let Some((key, path)) = route.split_once('/') else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let all = ctx.lib.read().unwrap().clone();
    let (lib, source, folder) = if key == ctx.cfg.key {
        (all.as_ref(), None, None)
    } else if let Some((root, src)) = ctx.cfg.sources.iter().find(|(p, src)| {
        src.personal() && src.share && ctx.cfg.links.get(*p).is_some_and(|k| k == key)
    }) && let Some(scoped) = all.private.get(root)
    {
        (scoped, Some(src), Some(root.as_str()))
    } else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let base = format!("http://{}:{}/{key}", ctx.cfg.ip, ctx.cfg.port);

    // Resolve scope once, before any listing, art or metadata lookup.
    let scoped_rows = || {
        let mut rows = if source.is_some() {
            private::rows()
        } else {
            Vec::new()
        };
        rows.extend(
            ctx.rows
                .read()
                .unwrap()
                .iter()
                .filter(|r| {
                    r.enabled
                        && if let Some(root) = folder {
                            r.collection.personal && r.source == root
                        } else {
                            !r.collection.personal && !ctx.cfg.personal(&r.source)
                        }
                })
                .cloned(),
        );
        rows
    };
    let method_is_get = method == Method::GET;
    let local_check = (peer.ip().is_loopback() || peer.ip().to_string() == ctx.cfg.ip)
        && headers
            .get(USER_AGENT)
            .is_some_and(|v| v == "Cineso-Diagnostics");
    let response = if path == "manifest.json" {
        let rows = scoped_rows();
        let mut data = match source {
            Some(src) => private::manifest(src, key, &rows),
            None => manifest(&rows),
        };
        if let Some(catalogs) = data["catalogs"].as_array_mut() {
            for (entry, row) in catalogs.iter_mut().zip(&rows) {
                if let Some(id) = row.collection.art.strip_prefix("art:") {
                    entry["poster"] = json!(format!("{base}/art/{id}"));
                }
            }
        }
        Json(data).into_response()
    } else if let Some(id) = path.strip_prefix("art/") {
        let cover = scoped_rows()
            .iter()
            .any(|r| r.collection.art.strip_prefix("art:") == Some(id));
        private::art(lib, id, cover).await
    } else if let Some(file) = path.strip_prefix("captions/") {
        captions(lib, file).await
    } else if let Some(file) = path.strip_prefix("play/") {
        video(lib, file, headers, method, &ctx.activity, peer.ip()).await
    } else if let Some(api) = path.strip_suffix(".json") {
        let mut parts = api.splitn(4, '/');
        let resource = parts.next().unwrap_or("");
        let kind = parts.next().unwrap_or("");
        let id = parts.next().unwrap_or("");
        match resource {
            "catalog" => catalog(
                &scoped_rows(),
                lib,
                kind,
                id,
                &uri,
                &base,
                source.map(|s| s.search),
            ),
            "meta" => metadata(lib, kind, id, &base),
            "stream" => streams(lib, kind, id, &base, *ctx.preference.read().unwrap()),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    } else {
        StatusCode::NOT_FOUND.into_response()
    };
    if response.status().is_success() && !local_check {
        let stage = if path.starts_with("stream/") {
            "Checking streams"
        } else if path.starts_with("catalog/") || path.starts_with("meta/") {
            "Browsing"
        } else if path == "manifest.json" {
            "Connected"
        } else if path.starts_with("play/") {
            "Idle"
        } else {
            ""
        };
        let manifest = (path == "manifest.json"
            && method_is_get
            && !peer.ip().is_loopback()
            && peer.ip().to_string() != ctx.cfg.ip)
            .then_some(folder.unwrap_or("main"));
        ctx.activity
            .lock()
            .unwrap()
            .seen(peer.ip(), stage, manifest);
    }
    cors(response)
}

async fn captions(lib: &Library, file: &str) -> Response {
    let item = file.rsplit_once('.').and_then(|(id, ext)| {
        lib.movies.iter().flat_map(|m| &m.versions).find_map(|v| {
            v.subtitles
                .iter()
                .find(|s| s.id == id && s.ext == ext)
                .map(|s| (s, &v.root))
        })
    });
    if let Some((s, root)) = item
        && let Some(body) = subtitles::load(s, root).await
    {
        (
            [
                (CONTENT_TYPE, subtitles::mime(&s.ext).unwrap()),
                (X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            body,
        )
            .into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

async fn video(
    lib: &Library,
    file: &str,
    headers: HeaderMap,
    method: Method,
    tracker: &super::activity::SharedTracker,
    ip: IpAddr,
) -> Response {
    let video = file.rsplit_once('.').and_then(|(id, ext)| {
        lib.movies.iter().find_map(|m| {
            m.versions
                .iter()
                .find(|v| v.id == id && v.ext == ext)
                .map(|v| (m, v))
        })
    });
    if let Some((movie, v)) = video {
        play(movie, v, headers, method, tracker, ip)
            .await
            .unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

fn metadata(lib: &Library, kind: &str, id: &str, base: &str) -> Response {
    let Some(key) = title_key(kind, id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(title) = lib
        .movies
        .iter()
        .find(|m| m.kind() == kind && m.matches_id(&key))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };

    // A cached ns_ row can still open the title. Return its current identity
    // so the player and the episode list agree with fresh catalog results.
    let public = title.catalog_id();
    let siblings = lib
        .movies
        .iter()
        .filter(|m| m.kind() == kind && m.id != title.id && m.catalog_id() == public);
    let mut meta = title.detail_with(siblings);
    private::resolve(&mut meta, base);
    Json(json!({"meta":meta})).into_response()
}

fn streams(lib: &Library, kind: &str, id: &str, base: &str, pref: Preference) -> Response {
    let Some((public, episode)) = stream_key(kind, id) else {
        return Json(json!({"streams":[]})).into_response();
    };
    let mut list = lib
        .movies
        .iter()
        .filter(|m| m.kind() == kind && m.matches_id(&public))
        .flat_map(|m| &m.versions)
        .filter(|v| episode.is_none_or(|ep| v.episodes.contains(&ep)))
        .collect::<Vec<_>>();
    list.sort_by_key(|v| collections::priority(pref, v));
    let mut counts = std::collections::HashMap::new();
    for video in &list {
        *counts.entry(&video.quality).or_insert(0usize) += 1;
    }
    let streams = list
        .iter()
        .map(|v| stream(v, base, counts[&v.quality] > 1))
        .collect::<Vec<_>>();
    Json(json!({"streams":streams})).into_response()
}

fn catalog(
    rows: &[Row],
    lib: &Library,
    kind: &str,
    id: &str,
    uri: &Uri,
    base: &str,
    personal: Option<bool>,
) -> Response {
    let Some(row) = rows
        .iter()
        .find(|r| r.kind == kind && r.id == id && r.enabled)
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let extra = uri
        .path()
        .split_once(&format!("/catalog/{kind}/{id}/"))
        .and_then(|(_, p)| p.strip_suffix(".json"))
        .unwrap_or("");
    let mut query = String::new();
    let mut offset = 0;
    for (k, v) in url::form_urlencoded::parse(extra.as_bytes()) {
        match k.as_ref() {
            "search" if personal == Some(false) => {
                return Json(json!({"metas":[]})).into_response();
            }
            "search" => query = norm(&v),
            "skip" => offset = v.parse::<usize>().unwrap_or(0),
            _ => {}
        }
    }
    let today = crate::library::personal::today();
    let results = collections::select(row, lib, &query, |m| {
        personal.is_none() || row.collection.personal || private::includes(row, m, &today)
    });
    let metas = results
        .into_iter()
        .skip(offset)
        .take(100)
        .map(|m| {
            let mut meta = m.preview();
            private::resolve(&mut meta, base);
            meta
        })
        .collect::<Vec<_>>();
    Json(json!({"metas": metas})).into_response()
}
