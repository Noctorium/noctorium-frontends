//! The rules of a smart playlist, as the app's own dialog has them.

use super::marks;
use serde_json::{json, Value};

/// Each rule: its name on the wire, before and after its value, and the value a new one starts from.
pub const RULES: [(&str, &str, &str, Option<i64>); 10] = [
    ("LIKED", "Liked", "", None),
    ("NOT_LIKED", "Not liked", "", None),
    ("PLAYED_WITHIN_DAYS", "Played in the last", "days", Some(30)),
    ("NOT_PLAYED_WITHIN_DAYS", "Not played in the last", "days", Some(30)),
    ("NEW_WITHIN_DAYS", "First played in the last", "days", Some(7)),
    ("PLAYED_AT_LEAST", "Played at least", "times", Some(3)),
    ("SERVICE", "From the service", "", None),
    ("ARTIST", "By the artist", "", None),
    ("SHORTER_THAN_SECONDS", "Shorter than", "seconds", Some(150)),
    ("LONGER_THAN_SECONDS", "Longer than", "seconds", Some(360)),
];
pub const ORDERS: [(&str, &str); 5] = [("MOST_PLAYED", "Most played"), ("LAST_PLAYED", "Played most lately"), ("LONGEST_AGO", "Played longest ago"), ("RANDOM", "Shuffled"), ("TITLE", "By title")];
pub const SERVICES: [&str; 8] = ["YOUTUBE_MUSIC", "SOUNDCLOUD", "SPOTIFY", "BANDCAMP", "APPLE_MUSIC", "DEEZER", "TIDAL", "LOCAL"];

/// The ready-made ones the app offers.
pub fn ready_made() -> [(&'static str, Value); 6] {
    [
        ("On repeat", json!({ "rules": [{ "kind": "PLAYED_WITHIN_DAYS", "number": 30 }, { "kind": "PLAYED_AT_LEAST", "number": 3 }], "limit": 50 })),
        ("Forgotten likes", json!({ "rules": [{ "kind": "LIKED" }, { "kind": "NOT_PLAYED_WITHIN_DAYS", "number": 90 }], "order": "RANDOM" })),
        ("New to you", json!({ "rules": [{ "kind": "NEW_WITHIN_DAYS", "number": 7 }], "order": "LAST_PLAYED" })),
        ("Rediscover", json!({ "rules": [{ "kind": "PLAYED_AT_LEAST", "number": 3 }, { "kind": "NOT_PLAYED_WITHIN_DAYS", "number": 60 }], "order": "RANDOM" })),
        ("Short songs", json!({ "rules": [{ "kind": "SHORTER_THAN_SECONDS", "number": 150 }], "order": "RANDOM" })),
        ("Liked mix", json!({ "rules": [{ "kind": "LIKED" }], "limit": 100, "order": "RANDOM" })),
    ]
}

/// `rules` with what Noctorium leaves out for being at its default filled in.
pub fn full(rules: &Value) -> Value {
    json!({
        "rules": rules["rules"].as_array().cloned().unwrap_or_default(),
        "matchAll": rules["matchAll"].as_bool().unwrap_or(true),
        "limit": rules["limit"].as_i64().unwrap_or(50),
        "order": rules["order"].as_str().unwrap_or("MOST_PLAYED"),
    })
}

pub fn service_name(name: &str) -> &str {
    if name == "LOCAL" { "This computer" } else { marks::name(name) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_left_at_their_defaults_are_filled_in() {
        let rules = full(&json!({ "rules": [{ "kind": "LIKED" }], "order": "RANDOM" }));
        assert_eq!(rules, json!({ "rules": [{ "kind": "LIKED" }], "matchAll": true, "limit": 50, "order": "RANDOM" }));
        for (_, made) in ready_made() {
            for rule in full(&made)["rules"].as_array().unwrap() {
                let known = RULES.iter().find(|r| Some(r.0) == rule["kind"].as_str()).expect("a rule the dialog can draw");
                assert_eq!(known.3.is_some(), rule["number"].is_i64());
            }
        }
    }
}
