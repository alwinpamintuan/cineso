//! Technical information and sidecar tracks for individual video files.
pub mod artwork;
mod ffprobe;
pub mod reels;
pub use ffprobe::tool_path;
pub mod inspection;
mod metadata;
pub mod subtitles;
