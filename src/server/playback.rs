//! File serving and single-range seeking.
use super::activity::SharedTracker;
use crate::library::{Movie, Video, mime};
use axum::{
    body::Body,
    http::{HeaderMap, Method, header::*},
    response::Response,
};
use std::io::SeekFrom;
use std::net::IpAddr;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
};
use tokio_util::io::ReaderStream;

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

pub(super) async fn play(
    movie: &Movie,
    v: &Video,
    headers: HeaderMap,
    method: Method,
    tracker: &SharedTracker,
    ip: IpAddr,
) -> Option<Response> {
    // Serve only indexed files. Recheck the resolved path on every open.
    let path = tokio::fs::canonicalize(&v.path).await.ok()?;
    if !path.starts_with(&v.root) || path != v.path {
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
    let body = if method == Method::HEAD || len == 0 {
        Body::empty()
    } else {
        let reader = tracker.lock().unwrap().track(file.take(len), ip, movie, v);
        Body::from_stream(ReaderStream::with_capacity(reader, 256 * 1024))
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
