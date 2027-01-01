use super::{
    APP, CURRENT, DEFAULT_REPO, INDEX, MAX, PUBLIC_KEY, Status,
    cache::{atomic_write, cache_path, pending, pending_with_key},
    can_restart,
    github::{Asset, Release, endpoint_allowed, fetch_release},
    install::locked_copy,
    repository,
    verification::{Manifest, version, x64_image},
};
use crate::config;
use crate::{library, server};
use anyhow::{Result, bail};
use reqwest::blocking::Client;
use std::sync::{Arc, RwLock};
use std::{fs, io::Read, path::PathBuf, time::Duration};

// Fixed P-256 test vector from an ephemeral test key. No private key is required.
const TEST_PUBLIC: &str = "45435331200000006F4877CFD74E309CE3E58DF84D1E313A293F4A42E15BE99C038F05E4FFF13A3C357CECF39274C5BDACB76692ADFE00F946BB0CF50A1F0CC4213BA6E143764E58";
const TEST_DATA: &[u8] = &{
    let mut f = [0u8; 512];
    f[0] = 77;
    f[1] = 90;
    f[60] = 128;
    f[128] = 80;
    f[129] = 69;
    f[132] = 100;
    f[133] = 134;
    f[152] = 11;
    f[153] = 2;
    f
};
fn manifest() -> Manifest {
    Manifest {
        version:"99.1.2".into(),
        size:TEST_DATA.len() as u64,
        sha256:"432350b58cc26fe17f263005fe0b85e73dfaa9e45db6c22a2f8f2340c5efe1d0".into(),
        signature:"A62E2616961FFF3221C509DAF52B5660692DE49DA881AE87BD30E14608F002E7C4160A851E22B4AB8DD4976892008EBA112F11B9B87455C89E59106970540BD2".into()
    }
}

#[test]
fn rejects_incompatible_windows_images() {
    assert!(!x64_image(b"MZ bad test image"));
    assert!(x64_image(TEST_DATA));
    let mut altered = TEST_DATA.to_vec();
    altered[133] = 0;
    assert!(!x64_image(&altered));
}

fn release() -> Release {
    Release {
        tag_name: "v99.1.2".into(),
        draft: false,
        prerelease: false,
        assets: vec![
            Asset {
                name: INDEX.into(),
                state: "uploaded".into(),
                size: 320,
                id: 1,
            },
            Asset {
                name: APP.into(),
                state: "uploaded".into(),
                size: TEST_DATA.len() as u64,
                id: 2,
            },
        ],
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let tmp = std::env::temp_dir().join(config::token());
        fs::create_dir(&tmp).unwrap();
        Self(tmp)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stage_fixture(tmp: &Scratch, manual: bool) -> Result<Status> {
    fetch_release(
        &release(),
        &tmp.0,
        DEFAULT_REPO,
        manual,
        TEST_PUBLIC,
        |a| match a.id {
            1 => Ok(serde_json::to_vec(&manifest())?),
            2 => Ok(TEST_DATA.into()),
            _ => bail!("Unknown asset"),
        },
        |_| {},
    )
}

#[test]
fn only_public_github_and_stable_upgrades() {
    assert_eq!(
        repository("https://github.com/alwinpamintuan/cineso.git").unwrap(),
        DEFAULT_REPO
    );
    for s in [
        "https://other.org/owner/repo",
        "../a",
        "owner/a?x",
        "foo/bar/baz",
        "owner/..",
        "user:pass@x/y",
        "file:///a/b",
    ] {
        assert!(repository(s).is_err());
    }
    assert!(endpoint_allowed(
        &url::Url::parse("https://release-assets.githubusercontent.com/blob").unwrap()
    ));
    for bad in [
        "http://github.com/release",
        "https://github.com.example.com/x",
        "https://evil@github.com/file",
        "https://api.github.com:444/x",
    ] {
        assert!(!endpoint_allowed(&url::Url::parse(bad).unwrap()));
    }
    for bad in [
        "1.0",
        "1.0.2.4",
        "01.1.2",
        "2.3.0-rc1",
        "2.1.0+build",
        "2.11.-1",
    ] {
        assert!(version(bad).is_err());
    }
    assert!(version("0.10.0").unwrap() > version("0.9.12").unwrap());
    let mut r = release();
    r.draft = true;
    assert!(r.newer().unwrap().is_none());
    r.draft = false;
    r.prerelease = true;
    assert!(r.newer().unwrap().is_none());
    r.prerelease = false;
    for tag in [CURRENT, "v0.1.0"] {
        r.tag_name = tag.into();
        assert!(r.newer().unwrap().is_none());
    }
}

#[test]
fn verifies_publisher_version_size_and_payload() {
    let mut m = manifest();
    m.verify("99.1.2", TEST_PUBLIC).unwrap();
    assert!(m.verify("99.1.2", PUBLIC_KEY).is_err());
    assert!(m.verify("99.1.3", TEST_PUBLIC).is_err());
    assert!(m.check_file(b"MZ different").is_err());
    m.size += 1;
    assert!(m.verify("99.1.2", TEST_PUBLIC).is_err());
    let mut r = release();
    r.assets[1].size = MAX + 1;
    assert!(r.asset(APP, MAX).is_err());
    assert!(r.asset("Unknown", MAX).is_err());
    let tmp = Scratch::new();
    assert!(
        fetch_release(
            &release(),
            &tmp.0,
            DEFAULT_REPO,
            false,
            PUBLIC_KEY,
            |a| {
                assert_eq!(
                    a.id, 1,
                    "Rejected manifests must never fetch the executable"
                );
                Ok(serde_json::to_vec(&manifest())?)
            },
            |_| {}
        )
        .is_err()
    );
    assert!(!cache_path(&tmp.0, DEFAULT_REPO).exists());
}

#[test]
fn revalidates_before_install_and_respects_preferences() {
    let tmp = Scratch::new();
    let status = stage_fixture(&tmp, false).unwrap();
    assert!(can_restart(false, false, &status));
    assert!(!can_restart(true, false, &status));
    assert!(!can_restart(false, true, &status));
    assert!(
        pending_with_key(&tmp.0, DEFAULT_REPO, false, TEST_PUBLIC)
            .unwrap()
            .is_none()
    );
    assert!(
        pending_with_key(&tmp.0, "other/repo", true, TEST_PUBLIC)
            .unwrap()
            .is_none()
    );
    stage_fixture(&tmp, true).unwrap();
    assert_eq!(
        pending_with_key(&tmp.0, DEFAULT_REPO, false, TEST_PUBLIC)
            .unwrap()
            .unwrap()
            .1,
        TEST_DATA
    );
    assert!(pending(&tmp.0, DEFAULT_REPO, true).is_err());
    let path = cache_path(&tmp.0, DEFAULT_REPO);
    let mut data = fs::read(&path).unwrap();
    *data.last_mut().unwrap() ^= 1;
    fs::write(&path, data).unwrap();
    assert!(pending_with_key(&tmp.0, DEFAULT_REPO, true, TEST_PUBLIC).is_err());
}

#[test]
fn update_staging_preserves_open_stream_and_subsequent_seeks() {
    let tmp = Scratch::new();
    let len = 16 * 1024 * 1024;
    fs::write(tmp.0.join("Feature.2025.mkv"), vec![41u8; len]).unwrap();
    let lib = library::scan(tmp.0.to_str().unwrap()).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let cfg = config::Settings {
        ip: "127.0.0.1".into(),
        port: listener.local_addr().unwrap().port(),
        ..Default::default()
    };
    let url = format!("{}/play/{}.mkv", cfg.base(), lib.movies[0].versions[0].id);
    let srv = server::Server::serve(listener, cfg, Arc::new(RwLock::new(Arc::new(lib)))).unwrap();
    let client = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap();
    let mut stream = client.get(&url).send().unwrap().error_for_status().unwrap();
    let mut block = [0; 1024];
    stream.read_exact(&mut block).unwrap();
    let ready = stage_fixture(&tmp, true).unwrap();
    assert!(!can_restart(true, false, &ready));
    let paused = client
        .get(&url)
        .header("Range", "bytes=4500-4755")
        .send()
        .unwrap();
    assert_eq!(paused.status(), 206);
    assert_eq!(paused.bytes().unwrap().as_ref(), &[41u8; 256]);
    let mut rest = Vec::new();
    stream.read_to_end(&mut rest).unwrap();
    assert_eq!(rest.len(), len - block.len());
    assert!(rest.iter().all(|b| *b == 41));
    srv.stop();
}

#[test]
fn locked_destination_remains_unchanged() {
    let tmp = Scratch::new();
    let target = tmp.0.join(APP);
    let lock = locked_copy(&target, b"old").unwrap();
    assert!(atomic_write(&target, &[b"new"]).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"old");
    drop(lock);
    atomic_write(&target, &[b"new"]).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"new");
}
