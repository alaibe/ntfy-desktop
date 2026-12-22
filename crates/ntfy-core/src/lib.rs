//! The ntfy client without its UI: configuration, history, delivery rules and networking.

pub mod api;
pub mod client;
pub mod config;
pub mod connection;
pub mod delivery;
pub mod emoji;
pub mod history;
pub mod message;
pub mod storage;

/// Seconds since the Unix epoch.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
