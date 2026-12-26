#[path = "export/manifest.rs"]
mod service;
pub use service::DatasetManifest;

include!(concat!(env!("OUT_DIR"), "/dataset_export_modules.rs"));
