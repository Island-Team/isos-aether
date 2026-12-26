//! Shared speech monitor output contract.
pub const OUTPUT_PORT: &str = "speak_text";
pub const OUTPUT_TYPE: &str = "string@v0.1";

include!(concat!(env!("OUT_DIR"), "/hardware_speech_modules.rs"));
