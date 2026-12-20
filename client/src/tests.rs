use super::*;
use std::path::PathBuf;

/// Base's `web/fixtures/`: `NOCTORIUM_FIXTURES`, else the checkout beside this one.
fn fixtures() -> PathBuf {
    std::env::var("NOCTORIUM_FIXTURES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Noctorium-Base/web/fixtures"))
}

fn part(name: &str) -> News {
    let path = fixtures().join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    News::Part(name.into(), serde_json::from_str(&text).unwrap())
}

/// Each part read strictly: a field that no longer parses is an error here, not a silent default.
fn strictly<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let News::Part(_, data) = part(name) else { unreachable!() };
    serde_json::from_value(data).unwrap_or_else(|e| panic!("fixtures/{name}.json: {e}"))
}

#[test]
fn every_fixture_reads_as_its_type() {
    let _: Playback = strictly("playback");
    let queue: Queue = strictly("queue");
    assert!(!queue.tracks.is_empty() && !queue.tracks[0].title.is_empty());
    let home: Home = strictly("home");
    assert!(!home.sections.is_empty());
    let _: Search = strictly("search");
    let library: Library = strictly("library");
    assert!(!library.playlists.is_empty());
    assert!(library.open.and_then(|p| p.tracks).is_some_and(|t| !t.is_empty()));
    let _: Likes = strictly("likes");
    let _: Lyrics = strictly("lyrics");
    let settings: Settings = strictly("settings");
    assert!(settings.colours.background.starts_with('#') && settings.colours.accent.starts_with('#'));
    assert!(settings.desktop_app);
    let _: Downloads = strictly("downloads");
    let _: Connect = strictly("connect");
}

#[test]
fn a_song_sent_back_reads_as_the_same_song() {
    let queue: Queue = strictly("queue");
    for track in &queue.tracks {
        let back: Track = serde_json::from_value(track_json(track)).unwrap();
        assert_eq!(&back, track);
    }
}

#[test]
fn the_state_is_what_the_parts_said() {
    let mut state = State::default();
    for name in ["playback", "queue", "home", "library", "settings"] {
        assert!(state.apply(&part(name)));
    }
    assert!(state.connected);
    assert_eq!(state.settings.colours.name, state.settings.theme);
    assert!(state.raw.contains_key("home"));
    assert!(state.apply(&News::Lost));
    assert!(!state.connected && state.queue.tracks.is_empty());
}

#[test]
fn while_idle_the_current_song_is_the_queues() {
    let mut state = State::default();
    state.apply(&News::Part("queue".into(), json!({"tracks": [{"key": "a"}, {"key": "b"}], "currentIndex": 1})));
    assert_eq!(state.current().map(|t| t.key.as_str()), Some("b"));
    state.apply(&News::Part("playback".into(), json!({"status": "playing", "track": {"key": "c"}})));
    assert_eq!(state.current().map(|t| t.key.as_str()), Some("c"));
    state.apply(&News::Part("queue".into(), json!({"tracks": [], "currentIndex": -1})));
    state.apply(&News::Part("playback".into(), json!({"status": "idle"})));
    assert!(state.current().is_none());
}

#[test]
fn the_position_moves_on_only_while_playing() {
    let mut state = State::default();
    let playing = |status: &str| News::Part("playback".into(), json!({"status": status, "positionMs": 1000, "durationMs": 1500}));
    state.apply(&playing("paused"));
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(state.position_ms(), 1000);
    state.apply(&playing("playing"));
    std::thread::sleep(Duration::from_millis(30));
    assert!((1030..=1500).contains(&state.position_ms()));
}

#[test]
fn the_sidebar_lists_pinned_then_liked_then_the_rest() {
    let mut state = State::default();
    state.apply(&News::Part("library".into(), json!({
        "playlists": [
            {"key": "a", "title": "Mix"},
            {"key": "b", "title": "Liked Music", "liked": true},
            {"key": "c", "title": "Pinned"}
        ],
        "pinned": ["c"]
    })));
    let keys: Vec<&str> = state.sidebar_playlists().iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["c", "b", "a"]);
}

#[test]
fn likes_are_read_by_their_keys() {
    let mut state = State::default();
    state.apply(&News::Part("likes".into(), json!({"keys": ["yt:abc"]})));
    let song = |provider: &str, id: &str| Track { provider: provider.into(), id: id.into(), ..Default::default() };
    assert!(state.is_liked(&song("YOUTUBE_MUSIC", "abc")));
    assert!(!state.is_liked(&song("SOUNDCLOUD", "abc")));
}

#[test]
fn only_an_address_on_this_computer_is_taken() {
    assert_eq!(address(Some("http://127.0.0.1:7320/?key=k".into())), Ok("http://127.0.0.1:7320/?key=k".into()));
    for bad in [None, Some(""), Some("http://192.168.1.4:7320/"), Some("http://127.0.0.1:80@example.com/"), Some("https://127.0.0.1:7320/")] {
        assert_eq!(address(bad.map(str::to_string)), Err(NOT_FROM_NOCTORIUM.into()), "{bad:?}");
    }
}

#[test]
fn the_connection_and_covers_are_the_pages_own() {
    assert_eq!(live_address("http://127.0.0.1:7320/?key=abc").as_deref(), Some("ws://127.0.0.1:7320/api/live?key=abc"));
    assert_eq!(
        cover_address("http://127.0.0.1:7320/?key=abc", "https://i.ytimg.com/a.jpg?x=1").as_deref(),
        Some("http://127.0.0.1:7320/api/cover?key=abc&url=https%3A%2F%2Fi.ytimg.com%2Fa.jpg%3Fx%3D1"),
    );
}

#[test]
fn what_noctorium_says_is_read() {
    assert!(matches!(news_in(r#"{"kind":"part","name":"queue","data":{"tracks":[]}}"#), Some(News::Part(n, _)) if n == "queue"));
    assert_eq!(news_in(r#"{"kind":"reply","id":1,"error":"No track"}"#), Some(News::Notice("No track".into(), true)));
    assert_eq!(news_in(r#"{"kind":"reply","id":1}"#), None);
    assert_eq!(news_in(r#"{"kind":"open","url":"https://x"}"#), Some(News::Open("https://x".into())));
}

/// Against a running Noctorium: `NOCTORIUM_ADDRESS=… cargo test -- --ignored`.
#[test]
#[ignore]
#[cfg(feature = "connect")]
fn parts_come_from_noctorium() {
    let address = address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS");
    let (tell, heard) = channel();
    let _client = Client::connect(&address, move |news| {
        if let News::Part(name, _) = news {
            let _ = tell.send(name);
        }
    });
    while heard.recv_timeout(Duration::from_secs(10)).expect("parts from Noctorium") != "settings" {}
}
