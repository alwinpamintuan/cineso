//! Keep large responses open while a second peer streams and the first seeks.
use super::Scratch;
use cineso::{config, library, server::Server};
use reqwest::blocking::Client;
use std::{
    fs,
    io::{Read, Write},
    net::{IpAddr, TcpListener},
    sync::{Arc, RwLock},
    time::Duration,
};

fn client(last: u8) -> Client {
    Client::builder()
        .no_proxy()
        .local_address(IpAddr::from([127, 0, 0, last]))
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap()
}

#[test]
fn parallel_playback_seeks_and_disconnects_are_independent() {
    let tmp = Scratch::new();
    let mut file = fs::File::create(tmp.0.join("Cinema.2025.2160p.mkv")).unwrap();
    let block = vec![77u8; 1024 * 1024];
    for _ in 0..48 {
        file.write_all(&block).unwrap();
    }
    drop(file);
    fs::write(tmp.0.join("Cinema.2025.1080p.mp4"), b"other stream").unwrap();
    let lib = library::scan(tmp.0.to_str().unwrap()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let cfg = config::Settings {
        ip: "127.0.0.1".into(),
        port: listener.local_addr().unwrap().port(),
        ..Default::default()
    };
    let base = cfg.base();
    let url = |index: usize| {
        let v = &lib.movies[0].versions[index];
        format!("{base}/play/{}.{}", v.id, v.ext)
    };
    let title_id = lib.movies[0].id.clone();
    let (movie, alt) = (url(0), url(1));
    let server = Server::serve(listener, cfg, Arc::new(RwLock::new(Arc::new(lib)))).unwrap();
    let (tv, laptop) = (client(1), client(2));
    assert_eq!(
        tv.get(format!("{base}bad/manifest.json"))
            .send()
            .unwrap()
            .status(),
        404
    );
    assert!(server.sample().devices.is_empty());
    // A diagnostics request must not fabricate playback or a viewer.
    let peer = IpAddr::from([127, 0, 0, 1]);
    assert!(
        tv.head(&movie)
            .header("User-Agent", "Cineso-Diagnostics")
            .send()
            .unwrap()
            .status()
            .is_success()
    );
    assert!(server.sample().peers.is_empty());
    let get = |path: &str| {
        tv.get(format!("{base}/{path}.json"))
            .send()
            .unwrap()
            .error_for_status()
            .unwrap()
    };
    get("manifest");
    let contact = server.sample();
    assert_eq!(contact.peers[&peer].stage, "Connected");
    assert!(contact.manifests.is_empty());
    get("catalog/movie/shared");
    assert_eq!(server.sample().peers[&peer].stage, "Browsing");
    get(&format!("stream/movie/{title_id}"));
    let checking = server.sample();
    assert_eq!(checking.peers[&peer].stage, "Checking streams");
    assert!(checking.sessions.is_empty() && checking.total == 0);
    assert_eq!(tv.head(&movie).send().unwrap().status(), 200);
    assert_eq!(
        tv.get(&movie)
            .header("Range", "bytes=-0")
            .send()
            .unwrap()
            .status(),
        416
    );
    let idle = server.sample();
    assert_eq!(idle.devices.len(), 1);
    assert!(idle.sessions.is_empty());
    assert_eq!(idle.total, 0);
    let mut a = tv.get(&movie).send().unwrap();
    let mut b = laptop
        .get(&movie)
        .header("Range", "bytes=1000-")
        .send()
        .unwrap();
    assert_eq!(a.status(), 200);
    assert_eq!(b.status(), 206);
    let mut bytes = [0; 1024];
    a.read_exact(&mut bytes).unwrap();
    b.read_exact(&mut bytes).unwrap();
    let mut c = tv
        .get(&movie)
        .header("Range", "bytes=2048-")
        .send()
        .unwrap();
    c.read_exact(&mut bytes).unwrap();
    let live = server.sample();
    assert_eq!(live.devices.len(), 2);
    assert_eq!(live.peers[&peer].stage, "Streaming");
    assert!(live.peers[&peer].peak > 0.);
    assert_eq!(live.sessions[0].record.title_id, title_id);
    assert!(live.peers.values().all(|p| p.rates.len() <= 60));
    assert_eq!(live.sessions.len(), 2);
    assert_eq!(live.sessions[0].transfers, 2);
    assert_eq!(live.sessions[1].transfers, 1);
    assert!(
        live.sessions
            .iter()
            .all(|s| s.mbps > 0.0 && s.record.bytes >= 1024)
    );
    assert_eq!(
        live.total,
        live.sessions.iter().map(|s| s.record.bytes).sum::<u64>()
    );
    let seek = tv
        .get(&movie)
        .header("Range", "bytes=25165824-25166847")
        .send()
        .unwrap();
    assert_eq!(seek.status(), 206);
    assert_eq!(seek.bytes().unwrap().as_ref(), &[77u8; 1024]);
    assert_eq!(tv.get(&alt).send().unwrap().text().unwrap(), "other stream");
    assert_eq!(server.sample().sessions.len(), 3);
    drop(a);
    drop(c);
    let mut rest = Vec::new();
    b.read_to_end(&mut rest).unwrap();
    assert_eq!(rest.len(), 48 * 1024 * 1024 - 1000 - 1024);
    assert!(rest.iter().all(|b| *b == 77));
    let final_sample = server.stop();
    assert_eq!(final_sample.finished.len(), 3);
    let peer = final_sample
        .finished
        .iter()
        .find(|r| r.ip == IpAddr::from([127, 0, 0, 2]))
        .unwrap();
    assert_eq!(peer.bytes, 48 * 1024 * 1024 - 1000);
    assert_eq!(peer.title, "Cinema");
}
