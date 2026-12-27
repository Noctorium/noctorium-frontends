//! Noctorium Rust: a front-end of Noctorium. Noctorium (the Kotlin desktop app) plays, keeps the library and the
//! sign-ins; this window shows and steers it over the localhost wire (Noctorium-Base's `web/WIRE.md`), through the
//! `noctorium-client` crate. Its screens follow the Kotlin desktop's, in the same order and layout.

pub mod app;
mod bars;
mod covers;
pub mod icons;
mod keys;
pub mod look;
mod now;
mod pages;
mod playlists;
mod seekbar;
pub mod settings;
mod social;
mod sound;
mod volume;
mod widgets;
mod year;

pub use noctorium_client::desktop::{clock, lyrics_are_for, marks, track_json};

/// This build's version: the release tag's, which the release build passes in as NOCTORIUM_VERSION, or
/// Cargo's for a build of one's own -- as Noctorium Stats has it.
pub fn version() -> &'static str {
    const FROM_TAG: Option<&str> = option_env!("NOCTORIUM_VERSION");
    match FROM_TAG.map(|v| v.trim().trim_start_matches('v')).filter(|v| !v.is_empty()) {
        Some(version) => version,
        None => env!("CARGO_PKG_VERSION"),
    }
}

#[cfg(test)]
mod tests;
