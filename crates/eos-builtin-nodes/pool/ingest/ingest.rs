//! Ingest pool node declarations.
include!(concat!(env!("OUT_DIR"), "/pool_ingest_modules.rs"));

/// Stable type pin for callers constructing a built-in writer selection.
pub const WRITER_TYPE: &str = "eos.pool.ingest.writer@v0.2";
