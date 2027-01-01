//! Resolve a stable GitHub release and download its two assets.
use super::{
    APP, CURRENT, INDEX, MAX, META_MAX, PUBLIC_KEY, Status,
    cache::stage,
    verification::{Manifest, version},
};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{StatusCode, blocking::Client, redirect::Policy};
use serde::Deserialize;
use std::{io::Read, path::Path, time::Duration};

pub fn repository(input: &str) -> Result<String> {
    let s = input.trim().trim_end_matches('/');
    let s = s.strip_prefix("https://github.com/").unwrap_or(s);
    let s = s.strip_suffix(".git").unwrap_or(s);
    let (owner, repo) = s
        .split_once('/')
        .context("Enter a GitHub repository as owner/repo.")?;
    ensure!(
        !owner.is_empty()
            && owner.len() <= 39
            && owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !repo.is_empty()
            && repo.len() <= 100
            && !matches!(repo, "." | "..")
            && repo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')),
        "Enter a GitHub repository as owner/repo."
    );
    Ok(s.to_ascii_lowercase())
}

#[derive(Deserialize)]
pub(super) struct Asset {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) size: u64,
    pub(super) state: String,
}

#[derive(Deserialize)]
pub(super) struct Release {
    pub(super) tag_name: String,
    pub(super) draft: bool,
    pub(super) prerelease: bool,
    pub(super) assets: Vec<Asset>,
}

impl Release {
    pub(super) fn newer(&self) -> Result<Option<&str>> {
        if self.draft || self.prerelease {
            return Ok(None);
        }
        let tag = self.tag_name.strip_prefix('v').unwrap_or(&self.tag_name);
        Ok((version(tag)? > version(CURRENT)?).then_some(tag))
    }

    pub(super) fn asset(&self, name: &str, limit: u64) -> Result<&Asset> {
        let mut assets = self
            .assets
            .iter()
            .filter(|a| a.name == name && a.state == "uploaded");
        let a = assets
            .next()
            .with_context(|| format!("Release is missing {name}."))?;
        ensure!(
            assets.next().is_none() && (1..=limit).contains(&a.size),
            "Unexpected release assets."
        );
        Ok(a)
    }
}

pub(super) fn endpoint_allowed(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|h| {
            h == "api.github.com" || h == "github.com" || h.ends_with(".githubusercontent.com")
        })
}

fn download(client: &Client, url: String, json: bool, max: u64) -> Result<Option<Vec<u8>>> {
    let response = client
        .get(url)
        .header(
            "Accept",
            if json {
                "application/vnd.github+json"
            } else {
                "application/octet-stream"
            },
        )
        .send()
        .context("Cannot reach GitHub. Check your connection and try again.")?;
    match response.status() {
        StatusCode::NOT_FOUND if json => return Ok(None),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            bail!("GitHub limited this request. Try again later.")
        }
        StatusCode::OK => {}
        _ => bail!("GitHub could not deliver the release. Try again later."),
    }
    ensure!(
        response.content_length().is_none_or(|n| n <= max),
        "Update exceeds the download limit."
    );
    let mut body = Vec::new();
    response
        .take(max + 1)
        .read_to_end(&mut body)
        .context("The download was interrupted.")?;
    ensure!(
        body.len() as u64 <= max,
        "Update exceeds the download limit."
    );
    Ok(Some(body))
}

pub(super) fn fetch_release(
    release: &Release,
    dir: &Path,
    repo: &str,
    manual: bool,
    public: &str,
    mut load: impl FnMut(&Asset) -> Result<Vec<u8>>,
    progress: impl Fn(&str),
) -> Result<Status> {
    let Some(tag) = release.newer()? else {
        return Ok(Status::note("You’re up to date."));
    };
    let index = release.asset(INDEX, META_MAX)?;
    let m: Manifest =
        serde_json::from_slice(&load(index)?).context("Unreadable update manifest.")?;
    m.verify(tag, public)?;
    let binary = release.asset(APP, MAX)?;
    ensure!(
        binary.size == m.size,
        "Release size does not match its signature."
    );
    progress(&format!("Downloading version {tag}…"));
    let bytes = load(binary)?;
    progress("Verifying the download…");
    stage(dir, repo, &m, &bytes, manual)?;
    Ok(Status {
        ready: Some(tag.to_string()),
        message: format!("Version {tag} is ready for the next launch."),
        ..Default::default()
    })
}

pub fn check(dir: &Path, repo: &str, manual: bool, progress: impl Fn(&str)) -> Result<Status> {
    let repo = repository(repo)?;
    let client = Client::builder()
        .https_only(true)
        .user_agent(concat!("Cineso/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(100))
        .redirect(Policy::custom(|a| {
            if a.previous().len() < 6 && endpoint_allowed(a.url()) {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()?;
    let base = format!("https://api.github.com/repos/{repo}/releases");
    let Some(info) = download(&client, format!("{base}/latest"), true, 2 * 1024 * 1024)? else {
        return Ok(Status::note(
            "No public release found. Check the repository or try later.",
        ));
    };
    let release: Release =
        serde_json::from_slice(&info).context("GitHub returned invalid release data.")?;
    fetch_release(
        &release,
        dir,
        &repo,
        manual,
        PUBLIC_KEY,
        |a| {
            let bytes = download(&client, format!("{base}/assets/{}", a.id), false, a.size)?
                .context("Missing release file.")?;
            ensure!(bytes.len() as u64 == a.size, "Incomplete release file.");
            Ok(bytes)
        },
        progress,
    )
}
