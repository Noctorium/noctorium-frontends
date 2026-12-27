//! What the desktop front-ends that draw their own pages (Noctorium Rust, Noctorium Slint) share: everything about their
//! screens except the drawing. Behind the `desktop` feature, so that Tauri's WebAssembly does not carry it.

pub mod bars;
pub mod covers;
pub mod icon_paths;
pub mod keys;
pub mod marks;
pub mod playlists;
pub mod seekbar;
pub mod settings;
pub mod sound;
pub mod volume;
pub mod year;

use crate::parts::{Playlist, Track};
use crate::State;
use icon_paths::Icon;
use serde_json::{json, Value};

/// The pages, in the rail's order; the last three are reached from Home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Search,
    Link,
    Library,
    Downloads,
    NowPlaying,
    Queue,
    Connect,
    Settings,
    Year,
    Account,
    Together,
}

impl Page {
    pub const ALL: [Page; 12] = [
        Page::Home, Page::Search, Page::Link, Page::Library, Page::Downloads, Page::NowPlaying, Page::Queue, Page::Connect, Page::Settings, Page::Year,
        Page::Account, Page::Together,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Search => "Search",
            Page::Link => "Paste link",
            Page::Library => "Library",
            Page::Downloads => "Downloads",
            Page::NowPlaying => "Now playing",
            Page::Queue => "Queue",
            Page::Connect => "Connect",
            Page::Settings => "Settings",
            Page::Year => "Your year",
            Page::Account => "Your account",
            Page::Together => "Listen together",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Home => Icon::Home,
            Page::Search => Icon::Search,
            Page::Link => Icon::Link,
            Page::Library => Icon::Library,
            Page::Downloads => Icon::Downloads,
            Page::NowPlaying => Icon::NowPlaying,
            Page::Queue => Icon::Queue,
            Page::Connect => Icon::Connect,
            Page::Settings => Icon::Settings,
            Page::Year => Icon::Insights,
            Page::Account => Icon::Account,
            Page::Together => Icon::People,
        }
    }

    /// Whether Noctorium's rail has it, by its `Destination`'s name.
    pub fn shown(self, state: &State) -> bool {
        let name = match self {
            Page::NowPlaying => "NOW_PLAYING".to_string(),
            Page::Link => "LINK".to_string(),
            page => page.label().to_uppercase(),
        };
        !state.settings.desktop.hidden_pages.contains(&name)
    }
}

/// What the panel beside a page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    UpNext,
    Lyrics,
}

/// A song as the wire sends it (`WTrack`), for the commands that take a `track`.
pub fn track_json(track: &Track) -> Value {
    let artists = |list: &[crate::parts::Artist]| {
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

/// The services Home can be narrowed to.
pub const FILTERS: [(&str, &str); 8] = [
    ("ALL", "All"),
    ("YOUTUBE_MUSIC", "YouTube Music"),
    ("SOUNDCLOUD", "SoundCloud"),
    ("BANDCAMP", "Bandcamp"),
    ("SPOTIFY", "Spotify"),
    ("DEEZER", "Deezer"),
    ("TIDAL", "Tidal"),
    ("APPLE_MUSIC", "Apple Music"),
];

/// Home's mood radios.
pub const MOODS: [(&str, &str); 7] =
    [("FOCUS", "Focus"), ("GYM", "Gym"), ("CHILL", "Chill"), ("PARTY", "Party"), ("SLEEP", "Sleep"), ("SAD", "Sad"), ("HAPPY", "Happy")];

/// "Good morning" and so on, by this computer's clock, as `greeting()`.
pub fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        18..=22 => "Good evening",
        _ => "Still up",
    }
}

/// What a search looks for; people only for somebody who is one of them, with a username.
pub const KINDS: [(&str, &str); 5] = [("MUSIC", "Music"), ("PLAYLISTS", "Playlists"), ("ARTISTS", "Artists"), ("LYRICS", "Lyrics"), ("USERS", "Users")];

/// The services a search can look in.
pub const MODES: [(&str, &str); 9] = [
    ("HYBRID", "Hybrid"),
    ("SOUNDCLOUD", "SoundCloud"),
    ("YOUTUBE_MUSIC", "YouTube Music"),
    ("YOUTUBE_VIDEO", "YouTube Videos"),
    ("BANDCAMP", "Bandcamp"),
    ("SPOTIFY", "Spotify"),
    ("DEEZER", "Deezer"),
    ("TIDAL", "Tidal"),
    ("APPLE_MUSIC", "Apple Music"),
];

/// "A", "A and B", "A, B and C".
pub fn services_line(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "1 track", "12 tracks".
pub fn tracks_line(count: usize) -> String {
    format!("{count} {}", if count == 1 { "track" } else { "tracks" })
}

/// Whether a playlist from a service is an artist's page, which is drawn round.
pub fn is_artist(playlist: &Playlist) -> bool {
    playlist.owner_name.as_deref() == Some("Artist") || playlist.id.starts_with("artist:")
}

/// What a playlist's card says under its title: who made it and how many songs.
pub fn playlist_line(playlist: &Playlist) -> String {
    let count = playlist.track_count.map(|n| format!("{n} songs"));
    [playlist.owner_name.clone(), count].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// `ARTWORK` → `Artwork`, for a name the wire gives no title.
pub fn title_case(name: &str) -> String {
    let lower = name.replace('_', " ").to_lowercase();
    let mut chars = lower.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// The layouts of Now playing.
pub const LAYOUTS: [(&str, &str); 12] = [
    ("SIDE_BY_SIDE", "Side by side"),
    ("PANEL_LEFT", "Panel left"),
    ("STAGE", "Centre stage"),
    ("FOCUS", "Focus"),
    ("BANNER", "Banner"),
    ("SING_ALONG", "Sing along"),
    ("IMMERSIVE", "Full cover"),
    ("SPLIT", "Split"),
    ("COVER_FLOW", "Cover flow"),
    ("TURNTABLE", "Turntable"),
    ("POSTER", "Poster"),
    ("PLAYLIST", "Playlist"),
];

/// The line sung now: the last whose start has passed.
pub fn line_now(starts: &[Option<u64>], position: u64) -> Option<usize> {
    starts.iter().enumerate().rev().find(|(_, s)| s.is_some_and(|s| s <= position)).map(|(i, _)| i)
}

/// The line being sung, where the lyrics here are this song's and timed.
pub fn sung_line(state: &State, track: &Track) -> Option<String> {
    let source = state.lyrics.shown().filter(|s| s.synced && lyrics_are_for(state.lyrics.track_key.as_deref(), track))?;
    let starts: Vec<Option<u64>> = source.lines.iter().map(|l| l.start_ms).collect();
    line_now(&starts, state.position_ms()).map(|i| source.lines[i].text.trim().to_string()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_are_named_in_a_sentence() {
        assert_eq!(services_line(&["A"]), "A");
        assert_eq!(services_line(&["A", "B"]), "A and B");
        assert_eq!(services_line(&["A", "B", "C"]), "A, B and C");
        assert_eq!(title_case("TWO_TONE"), "Two tone");
        assert_eq!(greeting(8), "Good morning");
        assert_eq!(greeting(22), "Good evening");
        assert_eq!(greeting(23), "Still up");
    }

    #[test]
    fn the_line_sung_is_the_last_begun() {
        let starts = [Some(0), Some(1000), None, Some(3000)];
        assert_eq!(line_now(&starts, 0), Some(0));
        assert_eq!(line_now(&starts, 2500), Some(1));
        assert_eq!(line_now(&starts, 9000), Some(3));
        assert_eq!(line_now(&[Some(500)], 100), None);
    }
}
