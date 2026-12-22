//! Noctorium Rust: a front-end of Noctorium. Noctorium (the Kotlin desktop app) plays, keeps the library and the
//! sign-ins; this window shows and steers it over the localhost wire (Noctorium-Base's `web/WIRE.md`), through the
//! `noctorium-client` crate. Its screens follow the Kotlin desktop's, in the same order and layout.

pub mod app;
mod bars;
mod covers;
mod icon_paths;
pub mod icons;
mod keys;
pub mod look;
pub mod marks;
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

use noctorium_client::parts::Track;
use serde_json::{json, Value};

/// This build's version: the release tag's, which the release build passes in as NOCTORIUM_VERSION, or
/// Cargo's for a build of one's own -- as Noctorium Stats has it.
pub fn version() -> &'static str {
    const FROM_TAG: Option<&str> = option_env!("NOCTORIUM_VERSION");
    match FROM_TAG.map(|v| v.trim().trim_start_matches('v')).filter(|v| !v.is_empty()) {
        Some(version) => version,
        None => env!("CARGO_PKG_VERSION"),
    }
}

/// A song as the wire sends it (`WTrack`), for the commands that take a `track`.
pub fn track_json(track: &Track) -> Value {
    let artists = |list: &[noctorium_client::parts::Artist]| {
        list.iter().map(|a| json!({ "id": a.id, "name": a.name, "provider": a.provider })).collect::<Vec<_>>()
    };
    let album = track.album.as_ref().map(|a| {
        json!({ "id": a.id, "title": a.title, "artists": artists(&a.artists), "provider": a.provider, "artworkUrl": a.artwork_url })
    });
    json!({
        "key": track.key,
        "provider": track.provider,
        "id": track.id,
        "title": track.title,
        "artists": artists(&track.artists),
        "artistLine": track.artist_line,
        "album": album,
        "durationMs": track.duration_ms,
        "artworkUrl": track.artwork_url,
        "sourceUrl": track.source_url,
    })
}

/// Whether the lyrics Noctorium holds (`trackKey`: the queue key, then title, artists and length after `|`) are this song's.
pub fn lyrics_are_for(lyrics_key: Option<&str>, track: &Track) -> bool {
    lyrics_key.is_some_and(|k| k.split('|').next() == Some(track.key.as_str()))
}

/// `3:07`, `1:02:03`: a length or a position.
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod tests;
