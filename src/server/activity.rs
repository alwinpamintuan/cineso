//! Observe HTTP response bodies. A seek can end one request and start another.
//! Group a peer's requests for the same file, keeping each file handle independent.
use crate::library::{Movie, Video};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    net::IpAddr,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{
            AtomicU64, AtomicUsize,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
    task::{Context, Poll},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::io::{AsyncRead, ReadBuf};

const GRACE: Duration = Duration::from_secs(90);
const DEVICE_WINDOW: Duration = Duration::from_secs(300);

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Record {
    pub ip: IpAddr,
    #[serde(default)]
    pub title_id: String,
    pub title: String,
    pub quality: String,
    pub started: u64,
    pub duration: u64,
    pub bytes: u64,
}

#[derive(Clone, Serialize)]
pub struct Stream {
    #[serde(flatten)]
    pub record: Record,
    pub video_id: String,
    pub file: String,
    pub poster: String,
    pub media: String,
    pub size: u64,
    pub transfers: usize,
    pub mbps: f64,
    pub peak: f64,
    pub quiet: u64,
}

#[derive(Clone, Default, Serialize)]
pub struct Peer {
    pub stage: &'static str,
    pub rates: VecDeque<f64>,
    pub peak: f64,
}

#[derive(Default, Clone, Serialize)]
pub struct Activity {
    pub peers: BTreeMap<IpAddr, Peer>,
    // A successful remote manifest fetch is evidence of contact, not proof of installation.
    pub manifests: BTreeMap<String, u64>,
    pub sessions: Vec<Stream>,
    pub devices: BTreeMap<IpAddr, u64>,
    pub mbps: f64,
    pub total: u64,
    pub rates: VecDeque<f64>,
    #[serde(skip)]
    pub finished: Vec<Record>,
}

#[derive(Default)]
struct Counters {
    bytes: AtomicU64,
    open: AtomicUsize,
}

struct Session {
    counters: Arc<Counters>,
    live: Stream,
    record_history: bool,
    start: Instant,
    last: Instant,
}

impl Session {
    fn new(ip: IpAddr, movie: &Movie, v: &Video, now: Instant) -> Self {
        let mut title = movie.meta["name"].as_str().unwrap_or(&v.name).to_owned();
        for (s, e) in &v.episodes {
            title.push_str(&format!("  S{s:02}E{e:02}"));
        }
        let record = Record {
            ip,
            title,
            title_id: movie.id.clone(),
            quality: v.quality.clone(),
            started: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            duration: 0,
            bytes: 0,
        };
        Self {
            record_history: true,
            counters: Default::default(),
            start: now,
            last: now,
            live: Stream {
                record,
                video_id: v.id.clone(),
                file: v.name.clone(),
                size: v.size,
                poster: movie.meta["poster"].as_str().unwrap_or_default().to_owned(),
                media: v.media.as_ref().map(|m| m.summary()).unwrap_or_default(),
                transfers: 0,
                mbps: 0.0,
                peak: 0.0,
                quiet: 0,
            },
        }
    }
}

pub(super) struct Tracker {
    sessions: BTreeMap<(IpAddr, String), Session>,
    devices: BTreeMap<IpAddr, Instant>,
    peers: BTreeMap<IpAddr, Peer>,
    manifests: BTreeMap<String, Instant>,
    history: bool,
    last_sample: Instant,
    rates: VecDeque<f64>,
    total: u64,
}

impl Default for Tracker {
    fn default() -> Self {
        Self {
            sessions: Default::default(),
            devices: Default::default(),
            peers: Default::default(),
            manifests: Default::default(),
            history: true,
            last_sample: Instant::now(),
            rates: Default::default(),
            total: 0,
        }
    }
}
pub(super) type SharedTracker = Arc<Mutex<Tracker>>;

impl Tracker {
    pub(super) fn set_history(&mut self, enabled: bool) {
        self.history = enabled;
        if !enabled {
            for session in self.sessions.values_mut() {
                session.record_history = false;
            }
        }
    }

    pub(super) fn seen(&mut self, ip: IpAddr, stage: &'static str, manifest: Option<&str>) {
        // Peer addresses come from the socket, never forwarded headers.
        if self.devices.len() >= 128
            && !self.devices.contains_key(&ip)
            && let Some((&old, _)) = self.devices.iter().min_by_key(|(_, time)| **time)
        {
            self.devices.remove(&old);
            self.peers.remove(&old);
        }
        let now = Instant::now();
        let p = self.peers.entry(ip).or_default();
        if !stage.is_empty() || p.stage.is_empty() {
            p.stage = if stage.is_empty() { "Connected" } else { stage };
        }
        if let Some(scope) = manifest {
            self.manifests.insert(scope.to_owned(), now);
        }
        self.devices.insert(ip, now);
    }

    pub(super) fn track<R>(
        &mut self,
        reader: R,
        ip: IpAddr,
        movie: &Movie,
        v: &Video,
    ) -> Metered<R> {
        let now = Instant::now();
        let entry = self
            .sessions
            .entry((ip, v.id.clone()))
            .or_insert_with(|| Session::new(ip, movie, v, now));
        entry.record_history &= self.history && v.private_history.unwrap_or(true);
        entry.last = now;
        entry.counters.open.fetch_add(1, Relaxed);
        Metered {
            reader,
            counters: entry.counters.clone(),
        }
    }

    pub(super) fn sample(&mut self, now: Instant, stop: bool) -> Activity {
        let elapsed = now
            .saturating_duration_since(self.last_sample)
            .as_secs_f64()
            .max(0.001);
        self.last_sample = now;
        let mut result = Activity::default();
        self.sessions.retain(|_, s| {
            let live = &mut s.live;
            let open = s.counters.open.load(Acquire);
            let bytes = s.counters.bytes.load(Relaxed);
            let delta = bytes.saturating_sub(live.record.bytes);
            if open > 0 || delta > 0 || live.transfers > 0 {
                s.last = now;
            }
            live.transfers = open;
            live.record.bytes = bytes;
            live.record.duration = s.last.saturating_duration_since(s.start).as_secs();
            live.quiet = now.saturating_duration_since(s.last).as_secs();
            live.mbps = (delta as f64) * 8.0 / elapsed / 1_000_000.0;
            live.peak = live.peak.max(live.mbps);
            self.total = self.total.saturating_add(delta);
            result.mbps += live.mbps;
            if stop || (open == 0 && now.saturating_duration_since(s.last) >= GRACE) {
                if bytes > 0 && s.record_history {
                    result.finished.push(live.record.clone());
                }
                return false;
            }
            if open > 0 || bytes > 0 {
                self.devices
                    .entry(live.record.ip)
                    .and_modify(|t| *t = (*t).max(s.last))
                    .or_insert(s.last);
                result.sessions.push(live.clone());
            }
            open > 0 || bytes > 0
        });
        self.devices
            .retain(|_, last| now.saturating_duration_since(*last) < DEVICE_WINDOW);
        self.peers.retain(|ip, _| self.devices.contains_key(ip));
        self.manifests
            .retain(|_, time| now.saturating_duration_since(*time) < DEVICE_WINDOW);
        for (key, t) in &self.manifests {
            result
                .manifests
                .insert(key.clone(), now.saturating_duration_since(*t).as_secs());
        }
        for (&ip, &last) in &self.devices {
            let p = self.peers.entry(ip).or_default();
            let rate: f64 = result
                .sessions
                .iter()
                .filter(|s| s.record.ip == ip)
                .map(|s| s.mbps)
                .sum();
            p.peak = p.peak.max(rate);
            p.rates.push_back(rate);
            if p.rates.len() > 60 {
                p.rates.pop_front();
            }
            let mut info = p.clone();
            info.stage = if p.rates.iter().rev().take(5).any(|rate| *rate > 0.) {
                "Streaming"
            } else if now.saturating_duration_since(last).as_secs() >= 45 || p.stage.is_empty() {
                "Idle"
            } else {
                p.stage
            };
            result.peers.insert(ip, info);
            result
                .devices
                .insert(ip, now.saturating_duration_since(last).as_secs());
        }
        self.rates.push_back(result.mbps);
        if self.rates.len() > 60 {
            self.rates.pop_front();
        }
        result.rates = self.rates.clone();
        result.total = self.total;
        result
    }
}

// Count bytes actually read for a response, not the requested range length.
// No DB access, locks, or extra buffering on the per-chunk path.
pub(super) struct Metered<R> {
    reader: R,
    counters: Arc<Counters>,
}
impl<R: AsyncRead + Unpin> AsyncRead for Metered<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let poll = Pin::new(&mut self.reader).poll_read(cx, buf);
        let size = buf.filled().len() - before;
        if size > 0 {
            self.counters.bytes.fetch_add(size as u64, Relaxed);
        }
        poll
    }
}
impl<R> Drop for Metered<R> {
    fn drop(&mut self) {
        self.counters.open.fetch_sub(1, Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use std::fs;
    use tokio::io::AsyncReadExt;

    #[tokio::test]
    async fn bursts_expire_after_grace_and_paused_history_stays_private() {
        let dir = std::env::temp_dir().join(crate::config::token());
        fs::create_dir(&dir).unwrap();
        let path = dir.join("Test.S01E01.1080p.mkv");
        fs::write(&path, b"data").unwrap();
        let lib = library::scan(dir.to_str().unwrap()).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(&dir).unwrap();
        let m = &lib.movies[0];
        let ip = "127.0.0.1".parse().unwrap();
        let mut t = Tracker::default();
        for _ in 0..2 {
            let mut input = t.track(&b"video"[..], ip, m, &m.versions[0]);
            input.read_to_end(&mut vec![]).await.unwrap();
        }
        let now = Instant::now();
        let active = t.sample(now, false);
        assert_eq!(active.total, 10);
        assert_eq!(active.sessions.len(), 1);
        assert!(active.sessions[0].record.title.contains("S01E01"));
        assert_eq!(
            t.sample(now + Duration::from_secs(89), false)
                .sessions
                .len(),
            1
        );
        let done = t.sample(now + GRACE, false);
        assert!(done.sessions.is_empty());
        assert_eq!(done.finished.len(), 1);
        assert_eq!(done.finished[0].bytes, 10);
        assert_eq!(done.finished[0].duration, 0);
        assert!(t.sample(now + DEVICE_WINDOW, false).devices.is_empty());
        let mut t = Tracker::default();
        let mut input = t.track(&b"x"[..], ip, m, &m.versions[0]);
        input.read_to_end(&mut vec![]).await.unwrap();
        t.set_history(false);
        t.set_history(true);
        assert_eq!(t.sample(Instant::now() + GRACE, false).sessions.len(), 1);
        drop(input);
        assert!(t.sample(Instant::now(), true).finished.is_empty());
    }

    #[test]
    fn contact_window_decays_without_inventing_playback() {
        let mut t = Tracker::default();
        let peer = "192.168.0.11".parse().unwrap();
        t.seen(peer, "Connected", Some("main"));
        t.seen(peer, "Checking streams", None);
        let now = Instant::now();
        assert_eq!(t.sample(now, false).manifests["main"], 0);
        for i in 1..70 {
            t.sample(now + Duration::from_secs(i), false);
        }
        let idle = t.sample(now + Duration::from_secs(70), false);
        assert_eq!(idle.peers[&peer].stage, "Idle");
        assert_eq!(idle.peers[&peer].rates.len(), 60);
        assert!(idle.sessions.is_empty() && idle.finished.is_empty());
        let after = t.sample(now + DEVICE_WINDOW, false);
        assert!(after.manifests.is_empty() && after.devices.is_empty() && after.peers.is_empty());
    }
}
