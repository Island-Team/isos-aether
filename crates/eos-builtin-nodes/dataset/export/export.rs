//! Dataset manifest service shared by the EOS library and the optional graph declaration.
#[path = "export/manifest.rs"]
mod service;
pub use service::DatasetManifest;

include!(concat!(env!("OUT_DIR"), "/dataset_export_modules.rs"));
