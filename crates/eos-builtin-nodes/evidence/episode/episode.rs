#[path = "episode/recorder.rs"]
mod service;
pub use service::EpisodeRecorder;

include!(concat!(env!("OUT_DIR"), "/evidence_episode_modules.rs"));
