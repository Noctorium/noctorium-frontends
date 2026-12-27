//! Noctorium's wire for the Rust front-ends (Noctorium Rust, GTK, Tauri, Overlay): the connection to the player
//! page's `/api/live` on this computer, its parts as types ([parts]), and the [State] they add up to. Nothing plays
//! here: Noctorium plays, and a front-end shows and steers it. The contract is Noctorium-Base's `web/WIRE.md`.

#[cfg(feature = "desktop")]
pub mod desktop;
pub mod parts;

use parts::*;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::HashMap;
#[cfg(feature = "connect")]
use std::net::TcpStream;
#[cfg(feature = "connect")]
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
#[cfg(feature = "connect")]
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};
#[cfg(feature = "connect")]
use tungstenite::stream::MaybeTlsStream;
#[cfg(feature = "connect")]
use tungstenite::{Message, WebSocket};

/// What a front-end says when it was not opened by Noctorium.
pub const NOT_FROM_NOCTORIUM: &str = "Open this front end from Noctorium: Settings › Front end.";

/// Where Noctorium's page is: `given` (NOCTORIUM_ADDRESS), and only one on this computer, the only kind it hands out.
pub fn address(given: Option<String>) -> Result<String, String> {
    let address = given.unwrap_or_default().trim().to_string();
    let ours = ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"].iter().find_map(|p| address.strip_prefix(p));
    let port = ours.map(|rest| rest.split(['/', '?']).next().unwrap_or(""));
    match port {
        Some(port) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => Ok(address),
        _ => Err(NOT_FROM_NOCTORIUM.into()),
    }
}

/// The page's connection, from the address with its key: `http://127.0.0.1:7320/?key=k` → `ws://127.0.0.1:7320/api/live?key=k`.
#[cfg(any(feature = "connect", test))]
fn live_address(address: &str) -> Option<String> {
    let mut url = url::Url::parse(address).ok()?;
    url.set_scheme("ws").ok()?;
    url.set_path("/api/live");
    Some(url.to_string())
}

/// One of Noctorium's typefaces, by the file the settings name: `GET /api/font/…` with the key.
pub fn font_address(address: &str, file: &str) -> Option<String> {
    let mut url = url::Url::parse(address).ok()?;
    url.set_path(&format!("/api/font/{file}"));
    Some(url.to_string())
}

/// The account's stats over `range` (`30d`, `365d`...), the listener's clock `zone` minutes ahead of UTC: `GET /api/stats` with the key.
pub fn stats_address(address: &str, range: &str, zone: i32) -> Option<String> {
    let mut url = url::Url::parse(address).ok()?;
    url.set_path("/api/stats");
    url.query_pairs_mut().append_pair("range", range).append_pair("tz", &zone.to_string()).append_pair("limit", "10");
    Some(url.to_string())
}

/// A cover through Noctorium, for any artwork address: `GET /api/cover?url=…` with the key.
pub fn cover_address(address: &str, artwork: &str) -> Option<String> {
    let mut url = url::Url::parse(address).ok()?;
    let key = url.query_pairs().find(|(k, _)| k == "key").map(|(_, v)| v.into_owned())?;
    url.set_path("/api/cover");
    url.query_pairs_mut().clear().append_pair("key", &key).append_pair("url", artwork);
    Some(url.to_string())
}

/// What Noctorium said.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// One part of its state, by name, whole: `playback`, `queue`... See [State::apply].
    Part(String, Value),
    /// Something to show for a moment, and whether it went wrong.
    Notice(String, bool),
    /// Open this address in the browser.
    Open(String),
    /// Put this on the clipboard.
    Copy(String),
    /// What the music sounds like now, for a visualiser, after the `analysis` command: the bands, low to high, and
    /// each channel's peak and loudness, all from 0 to 1. Empty where there is nothing to show.
    Sound { bands: Vec<f32>, peaks: Vec<f32>, rms: Vec<f32> },
    /// The connection went; it is made again until Noctorium is back.
    Lost,
}

/// The connection to Noctorium, kept by a thread of its own; dropped, the thread ends. Only with the `connect`
/// feature (the default): a front-end drawn in WebAssembly reads the parts and leaves the connection to its host.
#[cfg(feature = "connect")]
pub struct Client {
    commands: Sender<Value>,
}

#[cfg(feature = "connect")]
impl Client {
    /// Connects to `address` (from [address]), calling `tell` on that thread with everything Noctorium says.
    pub fn connect(address: &str, tell: impl Fn(News) + Send + 'static) -> Client {
        let (commands, receiver) = channel::<Value>();
        let live = live_address(address);
        let _ = std::thread::Builder::new().name("noctorium".into()).spawn(move || {
            let Some(live) = live else { return };
            loop {
                match tungstenite::connect(live.as_str()) {
                    Ok((socket, _)) => {
                        if !keep(socket, &receiver, &tell) {
                            return;
                        }
                        tell(News::Lost);
                    }
                    Err(_) => tell(News::Lost),
                }
                // Gone for good once the client is: nothing would hear it.
                if matches!(receiver.try_recv(), Err(TryRecvError::Disconnected)) {
                    return;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        Client { commands }
    }

    /// One of WIRE.md's commands: `json!({"type": "toggle"})`, `json!({"type": "jump", "index": 2})`...
    pub fn command(&self, command: Value) {
        let _ = self.commands.send(command);
    }

    /// A command by its type and fields: `client.send("seek", json!({"positionMs": 1000}))`.
    pub fn send(&self, kind: &str, fields: Value) {
        let mut command = if fields.is_object() { fields } else { json!({}) };
        command["type"] = json!(kind);
        self.command(command);
    }
}

/// Reads and writes until the connection goes (true) or the client does (false).
#[cfg(feature = "connect")]
fn keep(mut socket: WebSocket<MaybeTlsStream<TcpStream>>, commands: &Receiver<Value>, tell: &impl Fn(News)) -> bool {
    if let MaybeTlsStream::Plain(stream) = socket.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
    }
    let mut id = 0u64;
    loop {
        loop {
            match commands.try_recv() {
                Ok(command) => {
                    id += 1;
                    let text = json!({ "kind": "command", "id": id, "command": command }).to_string();
                    if socket.send(Message::text(text)).is_err() {
                        return true;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                if let Some(news) = news_in(text.as_str()) {
                    tell(news);
                }
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return true,
        }
    }
}

/// What one message from Noctorium says, if it is anything a front-end shows.
pub fn news_in(text: &str) -> Option<News> {
    let message: Value = serde_json::from_str(text).ok()?;
    let field = |name: &str| message[name].as_str().map(str::to_string);
    match message["kind"].as_str()? {
        "part" => Some(News::Part(field("name")?, message["data"].clone())),
        "notice" => Some(News::Notice(field("text")?, matches!(message["tone"].as_str(), Some("bad" | "error")))),
        "reply" => field("error").map(|e| News::Notice(e, true)),
        "open" => Some(News::Open(field("url")?)),
        "copy" => Some(News::Copy(field("text")?)),
        "analysis" => {
            let list = |name: &str| message[name].as_array().map(|l| l.iter().filter_map(|v| v.as_f64().map(|v| v as f32)).collect()).unwrap_or_default();
            Some(News::Sound { bands: list("bands"), peaks: list("peaks"), rms: list("rms") })
        }
        _ => None,
    }
}

/// Everything Noctorium has said, as the parts' types; every part also kept as it came, in [State::raw].
#[derive(Debug, Clone, Default)]
pub struct State {
    pub connected: bool,
    pub playback: Playback,
    pub queue: Queue,
    pub home: Home,
    pub search: Search,
    pub library: Library,
    pub likes: Likes,
    pub lyrics: Lyrics,
    pub settings: Settings,
    pub downloads: Downloads,
    pub connect: Connect,
    pub raw: HashMap<String, Value>,
    /// This computer's clock when [playback] came, to move its position on between messages.
    playback_came: Option<u64>,
}

fn read<T: DeserializeOwned + Default>(data: &Value) -> T {
    serde_json::from_value(data.clone()).unwrap_or_default()
}

impl State {
    /// The picture of the Noctorium account signed in, if it has one.
    pub fn account_picture(&self) -> Option<&str> {
        let account = self.raw.get("account")?;
        account["avatar"].as_str().filter(|a| !a.is_empty() && account["signedIn"].as_bool() == Some(true))
    }

    /// Takes in what Noctorium said. True when it changed anything to draw.
    pub fn apply(&mut self, news: &News) -> bool {
        match news {
            News::Part(name, data) => {
                self.connected = true;
                match name.as_str() {
                    "playback" => {
                        self.playback = read(data);
                        self.playback_came = Some(now_ms());
                    }
                    "queue" => self.queue = read(data),
                    "home" => self.home = read(data),
                    "search" => self.search = read(data),
                    "library" => self.library = read(data),
                    "likes" => self.likes = read(data),
                    "lyrics" => self.lyrics = read(data),
                    "settings" => self.settings = read(data),
                    "downloads" => self.downloads = read(data),
                    "connect" => self.connect = read(data),
                    _ => {}
                }
                self.raw.insert(name.clone(), data.clone());
                true
            }
            News::Lost => {
                let was = self.connected;
                *self = State::default();
                was
            }
            _ => false,
        }
    }

    /// Where the song is now: the position Noctorium said, moved on by the time since, while it plays.
    pub fn position_ms(&self) -> u64 {
        let said = self.playback.position_ms;
        if self.playback.status != "playing" {
            return said;
        }
        let since = self.playback_came.map_or(0, |t| now_ms().saturating_sub(t));
        let moved = said + since;
        if self.playback.duration_ms > 0 { moved.min(self.playback.duration_ms) } else { moved }
    }

    /// The song the player bar shows: the one playing, or while idle the queue's current one, as Noctorium's own bar does.
    pub fn current(&self) -> Option<&Track> {
        let queued = usize::try_from(self.queue.current_index).ok().and_then(|i| self.queue.tracks.get(i));
        self.playback.track.as_ref().or(queued)
    }

    /// Whether this song is liked, by the key Noctorium keeps for it.
    pub fn is_liked(&self, track: &Track) -> bool {
        like_key(&track.provider, &track.id).is_some_and(|k| self.likes.keys.contains(&k))
    }

    /// The playlists for the sidebar, as the app lists them: pinned first, then each service's liked songs, then the rest.
    pub fn sidebar_playlists(&self) -> Vec<&Playlist> {
        let rank = |p: &Playlist| if self.library.pinned.contains(&p.key) { 0 } else if p.liked { 1 } else { 2 };
        let mut lists: Vec<&Playlist> = self.library.playlists.iter().collect();
        lists.sort_by_key(|p| rank(p));
        lists
    }
}

/// A song as the wire sends it (`WTrack`), for the commands that take a `track`.
pub fn track_json(track: &Track) -> Value {
    let artists = |list: &[Artist]| list.iter().map(|a| json!({ "id": a.id, "name": a.name, "provider": a.provider })).collect::<Vec<_>>();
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

/// The key a like is kept under, as Base's likeKeyOf.
pub fn like_key(provider: &str, id: &str) -> Option<String> {
    let prefix = match provider {
        "YOUTUBE_MUSIC" | "YOUTUBE_VIDEO" => "yt",
        "SOUNDCLOUD" => "sc",
        "SPOTIFY" => "spotify",
        "BANDCAMP" => "bc",
        "APPLE_MUSIC" => "am",
        "DEEZER" => "dz",
        "TIDAL" => "td",
        "LOCAL" => "local",
        "RADIO" => "radio",
        _ => return None,
    };
    Some(format!("{prefix}:{id}"))
}

/// Milliseconds since 1970 on this computer, the clock Noctorium's `at` is in.
pub fn now_ms() -> u64 {
    // SystemTime panics in a browser's WebAssembly; the page's clock instead.
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() as u64;
    #[cfg(not(target_arch = "wasm32"))]
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests;
