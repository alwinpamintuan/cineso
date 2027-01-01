//! Catalog matching and the shared, read-only library snapshot.
pub mod catalog;
pub mod collections;
pub mod health;
mod model;
pub mod monitor;
mod naming;
pub mod personal;
mod scan;

pub use model::{Library, Movie, Shared, Video, digest, mime, norm, rank};
pub use scan::{root, scan, scan_all};

/// Read a configured library without online queries or background monitoring.
pub fn local(
    s: &crate::config::Settings,
    db: &rusqlite::Connection,
    dir: &std::path::Path,
) -> anyhow::Result<Library> {
    let paths = s.folders().cloned().collect::<Vec<_>>();
    personal::snapshot(
        scan::Inventory::default().scan(&paths, &s.sources, &[])?,
        s,
        db,
        dir,
    )
}
