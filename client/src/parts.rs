//! The parts Noctorium sends, as types: the fields every front-end draws. Each follows its `W…` class in
//! Noctorium-Base's `web/.../Wire.kt` (see `web/WIRE.md`). Missing fields take their defaults and unknown ones are
//! ignored, so a newer Noctorium never breaks an older front-end.

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub provider: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artists: Vec<Artist>,
    pub provider: String,
    pub artwork_url: Option<String>,
}

/// A song. Send it back whole as `raw` in commands that take a `track`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Track {
    /// The queue key: what `jump`, `startAt` and the like refer to.
    pub key: String,
    pub provider: String,
    pub id: String,
    pub title: String,
    pub artists: Vec<Artist>,
    pub artist_line: String,
    pub album: Option<Album>,
    pub duration_ms: Option<u64>,
    pub artwork_url: Option<String>,
    pub source_url: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Playlist {
    /// What the playlist commands take.
    pub key: String,
    pub id: String,
    pub title: String,
    pub provider: String,
    pub owner_name: Option<String>,
    pub artwork_url: Option<String>,
    pub track_count: Option<u32>,
    pub is_public: Option<bool>,
    pub editable: bool,
    pub source_url: Option<String>,
    /// Only on the open playlist.
    pub tracks: Option<Vec<Track>>,
    /// A service's own liked songs, as Noctorium decides it.
    pub liked: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LocalPlaylist {
    pub id: String,
    pub title: String,
    pub tracks: Vec<Track>,
    pub artwork_url: Option<String>,
    /// The rules that choose its songs, for a smart playlist.
    pub smart: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Sleep {
    pub kind: String,
    pub remaining_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Playback {
    /// `idle`, `loading`, `playing`, `paused`, `error`...
    pub status: String,
    pub track: Option<Track>,
    pub error: Option<String>,
    pub volume: f32,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub muted: bool,
    pub boost: bool,
    pub output: String,
    pub sleep: Sleep,
    pub format: Option<String>,
    pub stop_after_current: bool,
    pub volume_boost_percent: u32,
    /// When Noctorium measured [position_ms], in its milliseconds since 1970.
    pub at: u64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Queue {
    pub tracks: Vec<Track>,
    pub current_index: i32,
    pub shuffle: bool,
    /// `OFF`, `ALL`, `ONE`.
    pub repeat: String,
    pub origin: Option<String>,
    pub suggestions: Vec<Track>,
    pub suggestions_from: Option<String>,
    pub has_next: bool,
    pub autoplay: String,
    pub radio: Option<String>,
    pub duration_ms: u64,
    pub elapsed_before_ms: u64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub provider: String,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Home {
    pub sections: Vec<Section>,
    pub loading: bool,
    /// Jump back in.
    pub recent: Vec<Track>,
    pub pinned: Vec<Track>,
    pub error: Option<String>,
    pub filter: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Search {
    pub query: String,
    pub mode: String,
    pub loading: bool,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub kind: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ArtistRow {
    pub title: String,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ArtistPage {
    pub name: String,
    pub provider: String,
    pub picture: Option<String>,
    pub banner: Option<String>,
    pub about: Option<String>,
    pub followers: Option<String>,
    pub page_url: Option<String>,
    pub popular: u32,
    pub rows: Vec<ArtistRow>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Library {
    /// In the Library's order: pinned first, then by when last played.
    pub playlists: Vec<Playlist>,
    pub local: Vec<LocalPlaylist>,
    pub loading: bool,
    pub loaded: bool,
    pub error: Option<String>,
    pub open: Option<Playlist>,
    pub open_local: Option<LocalPlaylist>,
    pub open_loading: bool,
    pub open_error: Option<String>,
    pub artist: Option<ArtistPage>,
    /// `local:<id>` for Noctorium's own playlists, [Playlist::key] for a service's.
    pub pinned: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Likes {
    pub keys: Vec<String>,
    pub busy: Vec<String>,
    pub sound_cloud_ready: bool,
    pub you_tube_ready: bool,
    pub spotify_ready: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Line {
    pub text: String,
    pub start_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LyricsSource {
    pub provider: String,
    pub name: String,
    pub status: String,
    pub synced: bool,
    pub lines: Vec<Line>,
    pub attribution: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Lyrics {
    pub track_key: Option<String>,
    pub loading: bool,
    pub sources: Vec<LyricsSource>,
    pub selected: Option<String>,
    pub error: Option<String>,
}

impl Lyrics {
    /// The source shown: the chosen one, else the first that found any.
    pub fn shown(&self) -> Option<&LyricsSource> {
        self.selected
            .as_ref()
            .and_then(|s| self.sources.iter().find(|x| &x.provider == s))
            .or_else(|| self.sources.iter().find(|x| !x.lines.is_empty()))
    }
}

/// The theme's colours, as `#rrggbb`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Colours {
    pub name: String,
    pub title: String,
    pub background: String,
    pub panel: String,
    pub card: String,
    pub text: String,
    pub subtext: String,
    pub accent: String,
    pub on_accent: Option<String>,
    pub light: bool,
    pub skin: String,
}

/// The settings front-ends draw by: the look, and which app serves them. The rest stays in the raw part.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    /// The colours in force, the cover's accent included.
    pub colours: Colours,
    pub accent: String,
    pub progress_bar_style: String,
    pub icon_set: String,
    pub home_layout: String,
    pub time_display: String,
    pub visualiser: String,
    pub service_badge_style: String,
    pub app_icon_style: String,
    pub animations: bool,
    pub version: String,
    /// Served by the desktop app to its front-ends.
    pub desktop_app: bool,
    /// The desktop's player bar: `INLINE`, `STACKED`...
    pub player_bar_style: String,
    pub taskbar_clock: bool,
    pub playback_speed: f32,
    /// Where Settings is reached from: `home`, `sidebar`...
    pub settings_button: String,
    /// How the desktop app is set out; missing from a Noctorium before 0.76.0.
    pub desktop: Desktop,
}

/// How the desktop app is set out: its writing, corners, player bar buttons and Now playing.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Desktop {
    pub font: String,
    /// The typeface's files, from `/api/font/<file>`; none for the system's own.
    pub font_file: Option<String>,
    pub font_bold_file: Option<String>,
    pub font_scale: Option<f32>,
    pub text_scale: Option<f32>,
    pub corner_scale: Option<f32>,
    /// `TOP` or `BOTTOM`.
    pub bar_position: String,
    pub hidden_buttons: Vec<String>,
    pub shown_buttons: Vec<String>,
    pub now_playing_layout: String,
    pub sidebar_playlists: Option<bool>,
    pub hidden_pages: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Download {
    pub track: Track,
    pub bytes: u64,
    pub at: u64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Job {
    pub track: Track,
    pub stage: String,
    pub progress: f32,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Downloads {
    pub entries: Vec<Download>,
    pub active: Vec<Job>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub kind: String,
}

/// Noctorium Connect: the devices this one can play on.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Connect {
    pub available: bool,
    pub enabled: bool,
    pub this_device: String,
    pub devices: Vec<Peer>,
    pub target: Option<Peer>,
    pub controlled_by: Option<String>,
    pub busy: bool,
}
