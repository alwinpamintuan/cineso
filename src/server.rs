use crate::{
    config::{Row, Settings},
    health,
    library::{Shared, Video, mime, norm, rank},
    subtitles,
};
use anyhow::{Context, Result};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode, header::*},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};
use std::{
    io::SeekFrom,
    net::TcpListener,
    sync::{Arc, RwLock},
};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
};
use tokio_util::io::ReaderStream;

struct ContextData {
    lib: Shared,
    cfg: Settings,
    rows: Arc<RwLock<Vec<Row>>>,
}

pub struct Server(tokio::runtime::Runtime, Arc<RwLock<Vec<Row>>>);
impl Server {
    pub fn start(cfg: Settings, lib: Shared) -> Result<Self> {
        cfg.validate()?;
        let tcp=TcpListener::bind((cfg.ip.as_str(),cfg.port)).context("Can't start sharing. Stop sharing in the older app first, or choose another port in Settings. Check the PC address too.")?;

        Self::serve(tcp, cfg, lib)
    }
    pub(crate) fn serve(tcp: TcpListener, cfg: Settings, lib: Shared) -> Result<Self> {
        tcp.set_nonblocking(true)?;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let rows = Arc::new(RwLock::new(cfg.rows.clone()));
        let state = Arc::new(ContextData {
            cfg,
            lib,
            rows: rows.clone(),
        });
        let app = Router::new()
            .route("/{*route}", get(request).options(options))
            .with_state(state);
        let listener = {
            let _enter = rt.enter();
            tokio::net::TcpListener::from_std(tcp)?
        };
        rt.spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Ok(Self(rt, rows))
    }
    pub fn set_rows(&self, rows: Vec<Row>) {
        *self.1.write().unwrap() = rows;
    }
    pub fn stop(self) {
        self.0.shutdown_background()
    }
}
fn manifest(rows: &[Row]) -> Value {
    let catalogs=rows.iter().filter(|r|r.enabled).map(|r|json!({"type":r.kind,"id":r.id,"name":r.name,"extra":[{"name":"search"},{"name":"skip"}]})).collect::<Vec<_>>();
    json!({"id":"local.nuvio.share","version":env!("CARGO_PKG_VERSION"),"name":"Cineso",
        "description":"Movies and TV shows from your personal library.",
        "types":["movie","series"],"resources":["catalog",{"name":"meta","types":["movie","series"],"idPrefixes":["ns_"]},
          {"name":"stream","types":["movie","series"],"idPrefixes":["ns_","tt","tmdb:","movie:","series:","tv:"]}],
        "catalogs":catalogs})
}
fn stream_key(kind: &str, id: &str) -> Option<(String, Option<(u32, u32)>)> {
    let (base, episode) = if kind == "series" {
        let (p, e) = id.rsplit_once(':')?;
        let (series, s) = p.rsplit_once(':')?;
        (series, Some((s.parse().ok()?, e.parse().ok()?)))
    } else {
        (id, None)
    };
    let base = base.strip_prefix("tmdb:").unwrap_or(base);
    let key = if base.starts_with("tt") || base.starts_with("ns_") {
        base.to_owned()
    } else {
        let n = base
            .strip_prefix(if kind == "movie" { "movie:" } else { "series:" })
            .or_else(|| {
                if kind == "series" {
                    base.strip_prefix("tv:")
                } else {
                    None
                }
            })
            .unwrap_or(base);
        format!("tmdb:{}", n.parse::<u64>().ok()?)
    };
    Some((key, episode))
}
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
async fn options() -> Response {
    cors(StatusCode::NO_CONTENT.into_response())
}
async fn request(
    State(ctx): State<Arc<ContextData>>,
    Path(route): Path<String>,
    method: Method,
    headers: HeaderMap,
    uri: axum::http::Uri,
) -> Response {
    let Some((key, path)) = route.split_once('/') else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if key != ctx.cfg.key {
        return StatusCode::NOT_FOUND.into_response();
    }
    let lib = ctx.lib.read().unwrap().clone();
    let r = if path == "manifest.json" {
        Json(manifest(&ctx.rows.read().unwrap())).into_response()
    } else if let Some(file) = path.strip_prefix("captions/") {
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
    } else if let Some(file) = path.strip_prefix("play/") {
        let video = file.rsplit_once('.').and_then(|(id, ext)| {
            lib.movies
                .iter()
                .flat_map(|m| &m.versions)
                .find(|v| v.id == id && v.ext == ext)
        });
        if let Some(v) = video {
            play(v, &v.root, headers, method)
                .await
                .unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
        } else {
            StatusCode::NOT_FOUND.into_response()
        }
    } else if let Some(api) = path.strip_suffix(".json") {
        let mut parts = api.splitn(4, '/');
        let resource = parts.next().unwrap_or("");
        let kind = parts.next().unwrap_or("");
        let id = parts.next().unwrap_or("");
        if resource == "catalog" {
            let rows = ctx.rows.read().unwrap();
            let Some(row) = rows
                .iter()
                .find(|r| r.kind == kind && r.id == id && r.enabled)
            else {
                return cors(StatusCode::NOT_FOUND.into_response());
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
                    "search" => query = norm(&v),
                    "skip" => offset = v.parse::<usize>().unwrap_or(0),
                    _ => {}
                }
            }
            let mut results = lib
                .movies
                .iter()
                .filter(|m| {
                    m.kind() == kind
                        && m.versions.iter().any(|v| health::accepts(row, m, v))
                        && (query.is_empty()
                            || norm(m.meta["name"].as_str().unwrap_or("")).contains(&query))
                })
                .collect::<Vec<_>>();
            results.sort_by_cached_key(|m| {
                let score = match row.sort.as_str() {
                    "year" => m.meta["releaseInfo"]
                        .as_str()
                        .and_then(|x| x.get(..4))
                        .and_then(|x| x.parse().ok())
                        .unwrap_or(0),
                    "recent" => m
                        .versions
                        .iter()
                        .filter(|v| health::accepts(row, m, v))
                        .map(|v| v.modified)
                        .max()
                        .unwrap_or(0),
                    "added" => m
                        .versions
                        .iter()
                        .filter(|v| health::accepts(row, m, v))
                        .map(|v| v.added)
                        .max()
                        .unwrap_or(0),
                    "quality" => m
                        .versions
                        .iter()
                        .filter(|v| health::accepts(row, m, v))
                        .map(|v| rank(v) as u64)
                        .max()
                        .unwrap_or(0),
                    _ => 0,
                };
                (
                    std::cmp::Reverse(score),
                    norm(m.meta["name"].as_str().unwrap_or("")),
                )
            });
            Json(json!({"metas":results.iter().skip(offset).take(100).map(|m|&m.meta).collect::<Vec<_>>()})).into_response()
        } else if resource == "meta" {
            if let Some(m) = lib
                .movies
                .iter()
                .find(|m| m.kind() == kind && (m.id == id || m.versions.iter().any(|v| v.id == id)))
            {
                let mut meta = m.detail();
                meta["id"] = json!(id);
                Json(json!({"meta":meta})).into_response()
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        } else if resource == "stream" {
            let Some((public, episode)) = stream_key(kind, id) else {
                return cors(Json(json!({"streams":[]})).into_response());
            };
            let mut list = lib
                .movies
                .iter()
                .filter(|m| {
                    m.kind() == kind
                        && (m.id == public
                            || m.ids.contains(&public)
                            || m.versions.iter().any(|v| v.id == public))
                })
                .flat_map(|m| &m.versions)
                .filter(|v| episode.is_none_or(|ep| v.episodes.contains(&ep)))
                .collect::<Vec<_>>();
            list.sort_by_key(|v| -rank(v));
            let mut counts = std::collections::HashMap::new();
            for video in &list {
                *counts.entry(&video.quality).or_insert(0usize) += 1;
            }
            let streams = list
                .iter()
                .map(|v| stream(v, &ctx.cfg.base(), counts[&v.quality] > 1))
                .collect::<Vec<_>>();
            Json(json!({"streams":streams})).into_response()
        } else {
            StatusCode::NOT_FOUND.into_response()
        }
    } else {
        StatusCode::NOT_FOUND.into_response()
    };
    cors(r)
}

pub(crate) fn stream(v: &Video, base: &str, duplicate: bool) -> Value {
    let mut label = if v.quality.is_empty() {
        "Cineso".into()
    } else {
        format!("Cineso  {}", v.quality)
    };
    if let Some(m) = &v.media
        && !m.range.is_empty()
    {
        label.push_str(&format!("  {}", m.range))
    }
    if duplicate {
        label.push_str(&format!("  ({:.2} GB)", v.size as f64 / 1e9))
    }
    let captions = v
        .subtitles
        .iter()
        .map(|s| {
            let url = format!("{base}/captions/{}.{}", s.id, s.ext);
            json!({"id":s.id,"lang":s.lang,"label":s.label,"url":url})
        })
        .collect::<Vec<_>>();
    let mut details = Vec::new();
    if let Some(m) = &v.media {
        details.push(m.summary());
    } else if !v.quality.is_empty() {
        details.push("Resolution from filename".to_owned());
    }
    let n = v.media.as_ref().map_or(0, |m| m.embedded.len()) + v.subtitles.len();
    if n > 0 {
        let mut text = format!("{n} subtitle track{}", if n == 1 { "" } else { "s" });
        if !captions.is_empty() {
            text.push_str(&format!("  /  {} external", captions.len()));
        }
        details.push(text);
    }
    details.push(v.name.clone());
    json!({"name":label,"title":v.name,"description":details.join("\n"),"url":format!("{base}/play/{}.{}",v.id,v.ext),
        "subtitles":captions,"behaviorHints":{"filename":v.name,"videoSize":v.size}})
}

fn range(value: &str, size: u64) -> Option<(u64, u64)> {
    if size == 0 {
        return None;
    }
    let (start, end) = value.trim().strip_prefix("bytes=")?.split_once('-')?;
    let last = size - 1;
    let first = if start.is_empty() {
        size.saturating_sub(end.parse().ok()?)
    } else {
        start.parse().ok()?
    };
    let final_byte = if start.is_empty() || end.is_empty() {
        last
    } else {
        last.min(end.parse().ok()?)
    };
    (first <= final_byte).then_some((first, final_byte))
}
async fn play(
    v: &Video,
    root: &std::path::Path,
    headers: HeaderMap,
    method: Method,
) -> Option<Response> {
    // Serve only indexed files. Recheck the resolved path on every open.
    let path = tokio::fs::canonicalize(&v.path).await.ok()?;
    if !path.starts_with(root) || path != v.path {
        return None;
    }
    let mut file = File::open(path).await.ok()?;
    let size = file.metadata().await.ok()?.len();
    let mut res = Response::builder()
        .header(CONTENT_TYPE, mime(&v.ext)?)
        .header(ACCEPT_RANGES, "bytes");
    let len = if let Some(value) = headers.get(RANGE) {
        let Some((start, end)) = range(value.to_str().ok()?, size) else {
            return res
                .status(416)
                .header(CONTENT_RANGE, format!("bytes */{size}"))
                .body(Body::empty())
                .ok();
        };
        file.seek(SeekFrom::Start(start)).await.ok()?;
        res = res
            .status(206)
            .header(CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
        end - start + 1
    } else {
        size
    };
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        Body::from_stream(ReaderStream::with_capacity(file.take(len), 256 * 1024))
    };
    res.header(CONTENT_LENGTH, len).body(body).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeks() {
        let n = 32_494_081_483;
        assert_eq!(
            range("bytes=8589934592-8589938687", n),
            Some((8589934592, 8589938687))
        );
        assert_eq!(range("bytes=-512", n), Some((n - 512, n - 1)));
        assert_eq!(range("bytes=1-", n), Some((1, n - 1)));
        for s in [
            "bytes=-0",
            "bytes=99999999999-",
            "bytes=9-1",
            "bytes=0-1,2-3",
            "oops",
        ] {
            assert!(range(s, n).is_none());
        }
    }
}
