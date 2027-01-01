//! HTTP server lifecycle. Each request gets a consistent library snapshot.
pub mod activity;
mod addon;
mod playback;
mod private;
mod routes;

use crate::{
    config::{Preference, Row, Settings},
    library::Shared,
};
use activity::{Activity, SharedTracker};
pub use addon::stream;
use anyhow::{Context, Result};
use axum::{Router, routing::get};
use routes::{options, request};
use std::{
    net::{SocketAddr, TcpListener},
    sync::{Arc, RwLock},
    time::Instant,
};

struct ContextData {
    activity: SharedTracker,
    lib: Shared,
    cfg: Settings,
    rows: Arc<RwLock<Vec<Row>>>,
    preference: Arc<RwLock<Preference>>,
}

pub struct Server {
    runtime: tokio::runtime::Runtime,
    rows: Arc<RwLock<Vec<Row>>>,
    preference: Arc<RwLock<Preference>>,
    tracker: SharedTracker,
}
impl Server {
    pub fn start(cfg: Settings, lib: Shared) -> Result<Self> {
        cfg.validate()?;
        let tcp = TcpListener::bind((cfg.ip.as_str(), cfg.port))
            .context(
                "Can't start sharing. Stop sharing in the older app first, or choose another port in Settings. Check the PC address too.",
            )?;

        Self::serve(tcp, cfg, lib)
    }

    pub fn serve(tcp: TcpListener, cfg: Settings, lib: Shared) -> Result<Self> {
        tcp.set_nonblocking(true)?;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let rows = Arc::new(RwLock::new(cfg.rows.clone()));
        let tracker = SharedTracker::default();
        tracker.lock().unwrap().set_history(cfg.keep_history);
        let preference = Arc::new(RwLock::new(cfg.preference));
        let state = Arc::new(ContextData {
            preference: preference.clone(),
            activity: tracker.clone(),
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
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });
        Ok(Self {
            preference,
            runtime: rt,
            rows,
            tracker,
        })
    }

    pub fn set_preference(&self, pref: Preference) {
        *self.preference.write().unwrap() = pref;
    }

    pub fn set_rows(&self, rows: Vec<Row>) {
        *self.rows.write().unwrap() = rows;
    }

    pub fn set_history(&self, enabled: bool) {
        self.tracker.lock().unwrap().set_history(enabled);
    }

    /// Sample once per second on the desktop event loop.
    pub fn sample(&self) -> Activity {
        self.tracker.lock().unwrap().sample(Instant::now(), false)
    }

    pub fn stop(self) -> Activity {
        self.runtime.shutdown_background();
        self.tracker.lock().unwrap().sample(Instant::now(), true)
    }
}
