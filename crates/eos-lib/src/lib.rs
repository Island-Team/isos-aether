//! EOS lifecycle event and command-journal policies over Island’s shared foundation.
//!
//! Generic clocks and I/O are compatibility exports; their implementation lives
//! in `island-foundation`. Owner-specific event admission and journals stay here.

pub mod io;
pub mod events;
pub mod diagnostics;
pub mod time;

pub mod command_journal;

/// The fixed EOS pool host for one Apply-generated robot profile.
pub const ROBOT_PROFILE_NODE: &str = "eos.pool.status.robot_profile@v0.2";
pub const ROBOT_PROFILE_FORMAT: &str = "robot_profile@v0.1";
pub const ROBOT_PROFILE_MARKDOWN: &str = "robot_profile_markdown@v0.1";
pub const ROBOT_PROFILE_MAX_BYTES: usize = 32_768;
pub const ROBOT_PROFILE_FILE: &str = "robot-profile.json";
