//! Rules and network protocol used by both the server and the client.
//!
//! The client runs the same movement code as the server so that your own
//! character reacts instantly, but the server's result always wins.

pub mod join_key;
pub mod movement;
pub mod protocol;
pub mod zone;

use core::time::Duration;

/// Simulation steps per second, on both sides.
pub const TICK_HZ: f64 = 32.0;

pub const DEFAULT_PORT: u16 = 5000;

/// Bump this when the protocol changes, so that old clients are refused.
pub const PROTOCOL_ID: u64 = 1;

pub fn tick_duration() -> Duration {
    Duration::from_secs_f64(1.0 / TICK_HZ)
}
