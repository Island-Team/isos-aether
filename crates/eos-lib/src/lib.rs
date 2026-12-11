//! EOS lifecycle event and command-journal policies over Island’s shared foundation.
//!
//! Generic clocks and I/O are compatibility exports; their implementation lives
//! in `island-foundation`. Owner-specific event admission and journals stay here.

pub mod io;
pub mod events;
pub mod diagnostics;
pub mod time;

pub mod command_journal;
