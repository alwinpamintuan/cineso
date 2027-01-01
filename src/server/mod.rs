//! HTTP server lifecycle. Each request gets a consistent library snapshot.
mod addon;
mod playback;
mod routes;

use crate::{
    config::{Row, Settings},
    library::Shared,
};
pub use addon::stream;
use anyhow::{Context, Result};
use axum::{Router, routing::get};
use routes::{options, request};
use std::{
    net::TcpListener,
    sync::{Arc, RwLock},
};

struct ContextData {
    lib: Shared,
    cfg: Settings,
    rows: Arc<RwLock<Vec<Row>>>,
}

pub struct Server(tokio::runtime::Runtime, Arc<RwLock<Vec<Row>>>);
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
