//! Against the wire's own fixtures (copied from Noctorium-Base's `web/fixtures/`): what this window reads and sends.

use crate::{clock, look, track_json};
use noctorium_client::parts::Track;
use noctorium_client::{News, State};
use serde_json::Value;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Every field the wire sent, and no other, with nulls left out on both sides.
fn without_nulls(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(map.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), without_nulls(v))).collect()),
        Value::Array(list) => Value::Array(list.iter().map(without_nulls).collect()),
        other => other.clone(),
    }
}

#[test]
fn a_song_goes_back_as_it_came() {
    for (part, at) in [("queue", "/tracks"), ("home", "/recent"), ("library", "/local/0/tracks")] {
        let data = fixture(part);
        for sent in data.pointer(at).and_then(Value::as_array).unwrap() {
            let track: Track = serde_json::from_value(sent.clone()).unwrap();
            assert_eq!(without_nulls(&track_json(&track)), without_nulls(sent), "{part}");
        }
    }
}

#[test]
fn the_parts_make_the_state_the_pages_draw() {
    let mut state = State::default();
    for part in ["queue", "library", "home", "settings"] {
        assert!(state.apply(&News::Part(part.into(), fixture(part))));
    }
    assert!(state.connected);
    assert_eq!(state.current().map(|t| t.title.as_str()), Some("Awake"), "the bar shows the queue's song while idle");
    assert!(!state.library.local.is_empty() && !state.library.playlists.is_empty());
    assert!(!state.home.recent.is_empty(), "Jump back in");
    let night = look::Look::of(&state.settings.colours);
    assert_eq!(night.page, look::hex("#000000", night.accent));
    assert_eq!(night.accent, eframe::egui::Color32::from_rgb(0xb4, 0x7c, 0xff));
    assert!(state.raw["settings"]["themes"].as_array().is_some_and(|t| t.len() > 3), "Settings' theme swatches");
}

#[test]
fn lyrics_are_matched_by_the_queue_key() {
    let track = Track { key: "YOUTUBE_MUSIC:abc".into(), ..Default::default() };
    assert!(crate::lyrics_are_for(Some("YOUTUBE_MUSIC:abc|Song|Artist|1000"), &track));
    assert!(!crate::lyrics_are_for(Some("YOUTUBE_MUSIC:abcd|Song|Artist|1000"), &track));
    assert!(!crate::lyrics_are_for(None, &track));
}

#[test]
fn colours_and_clocks_read() {
    assert_eq!(look::hex("#ff8000", eframe::egui::Color32::BLACK), eframe::egui::Color32::from_rgb(255, 128, 0));
    assert_eq!(look::hex("nonsense", eframe::egui::Color32::BLACK), eframe::egui::Color32::BLACK);
    assert_eq!(clock(187_000), "3:07");
    assert_eq!(clock(3_723_000), "1:02:03");
}
