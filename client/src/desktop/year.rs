//! Your year: the account's stats looked back on, page by page. A port of Base's `account/YearInReview.kt`.

use serde_json::Value;

/// Fewer plays than this is not a year to look back on.
const MIN_STREAMS: u64 = 20;

/// One page: what it says large, the line under it, and a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Leaf {
    pub big: String,
    pub about: String,
    pub list: Vec<String>,
}

fn hour_name(hour: u64) -> String {
    match hour {
        0 => "midnight".into(),
        12 => "noon".into(),
        _ => format!("{} {}", (hour + 11) % 12 + 1, if hour < 12 { "am" } else { "pm" }),
    }
}

fn service_name(code: &str) -> String {
    match code {
        "YOUTUBE_MUSIC" | "YOUTUBE_VIDEO" => "YouTube Music".into(),
        "LOCAL" => "Your files".into(),
        code => super::marks::name(code).to_string(),
    }
}

/// The pages for `stats` over `span`, or none with too few plays.
pub fn leaves(stats: &Value, span: &str) -> Option<Vec<Leaf>> {
    let number = |v: &Value| v.as_f64().unwrap_or(0.0) as u64;
    let list = |name: &str| stats[name].as_array().cloned().unwrap_or_default();
    let streams = number(&stats["streams"]);
    if streams < MIN_STREAMS {
        return None;
    }
    let leaf = |big: String, about: String, list: Vec<String>| Leaf { big, about, list };
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let mut pages = vec![leaf(format!("{} hours", number(&stats["msPlayed"]) / 3_600_000), format!("{span}: {streams} plays of {} songs.", number(&stats["uniqueTracks"])), vec![])];
    let songs: Vec<String> = list("topTracks").iter().take(5).enumerate().map(|(i, t)| format!("{}. {} — {}", i + 1, text(&t["title"]), text(&t["artist"]))).collect();
    if !songs.is_empty() {
        pages.push(leaf("Your top songs".into(), "Played most".into(), songs));
    }
    let artists: Vec<String> = list("topArtists").iter().take(5).enumerate().map(|(i, a)| format!("{}. {} · {} plays", i + 1, text(&a["artist"]), number(&a["streams"]))).collect();
    if !artists.is_empty() {
        pages.push(leaf("Your top artists".into(), "Heard most".into(), artists));
    }
    let mut services: Vec<(String, u64)> = Vec::new();
    for p in list("byProvider") {
        let (name, plays) = (service_name(p["provider"].as_str().unwrap_or_default()), number(&p["streams"]));
        match services.iter_mut().find(|s| s.0 == name) {
            Some(s) => s.1 += plays,
            None => services.push((name, plays)),
        }
    }
    let total = services.iter().map(|s| s.1).sum::<u64>().max(1);
    if let Some((name, plays)) = services.into_iter().max_by_key(|s| s.1) {
        let about = format!("{}% of your plays were on {name}.", plays * 100 / total);
        pages.push(leaf(name, about, vec![]));
    }
    pages.push(leaf(format!("{} days", number(&stats["streak"]["longest"])), "Your longest streak: days in a row with something playing.".into(), vec![]));
    // The busiest by plays where the reply has them, by minutes otherwise.
    let most = |name: &str, key: &str| {
        let size = |v: &Value| number(if v["streams"].is_number() { &v["streams"] } else { &v["minutes"] });
        list(name).iter().filter(|v| size(v) > 0).max_by_key(|v| size(v)).map(|v| number(&v[key]))
    };
    if let Some(hour) = most("hourly", "hour") {
        const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        let day = most("weekdays", "day").and_then(|d| DAYS.get((d as usize).wrapping_sub(1))).map_or(String::new(), |d| format!(", and {d} your busiest day"));
        pages.push(leaf(hour_name(hour), format!("Your busiest hour{day}."), vec![]));
    }
    Some(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_year_is_told_from_the_stats() {
        let stats = json!({
            "streams": 40, "uniqueTracks": 12, "msPlayed": 7_300_000, "streak": { "longest": 4 },
            "topTracks": [{ "title": "Awake", "artist": "Tycho", "streams": 9 }],
            "byProvider": [{ "provider": "YOUTUBE_MUSIC", "streams": 20 }, { "provider": "SOUNDCLOUD", "streams": 15 }, { "provider": "YOUTUBE_VIDEO", "streams": 5 }],
            "hourly": [{ "hour": 9, "minutes": 5 }, { "hour": 21, "minutes": 50 }], "weekdays": [{ "day": 7, "minutes": 3 }],
        });
        let pages = leaves(&stats, "Your year").unwrap();
        assert_eq!(pages[0].big, "2 hours");
        assert_eq!(pages[1].list, ["1. Awake — Tycho"]);
        assert!(pages.iter().any(|p| p.about == "62% of your plays were on YouTube Music."));
        assert_eq!(pages.last().unwrap().about, "Your busiest hour, and Sunday your busiest day.");
        assert_eq!(pages.last().unwrap().big, "9 pm");
        assert_eq!(leaves(&json!({ "streams": 3 }), "Your year"), None);
    }
}
