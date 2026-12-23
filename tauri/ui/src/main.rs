//! Noctorium Tauri's screens, written in Rust with Leptos and compiled to WebAssembly: the sidebar, Home, Search, Paste
//! a link, Library and its playlists, Downloads, Now playing, Queue, Connect and Settings, with Noctorium's player bar
//! along the foot and its theme's colours, in the Kotlin app's order and layout.
//!
//! Nothing plays here and nothing connects from here: the app's Rust side (src-tauri) holds the connection to
//! Noctorium, sends each message on as the `noctorium` event, and takes commands through `send`.

mod icons;
mod pages;

use leptos::prelude::*;
use noctorium_client::parts::Track;
use noctorium_client::{news_in, now_ms, track_json, News, State};
use serde_json::{json, Value};
use std::time::Duration;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], catch)]
    async fn listen(event: &str, handler: &Closure<dyn FnMut(JsValue)>) -> Result<JsValue, JsValue>;
}

/// The screens, as the app's Destination has them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Search,
    Link,
    Library,
    Playlist,
    Downloads,
    NowPlaying,
    Queue,
    Connect,
    Together,
    Settings,
}

/// What the playlist page shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Open {
    Service(String),
    Local(String),
}

/// Before Noctorium's parts come: waiting for them, asking for an address (opened on its own), or why not.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Start {
    Waiting,
    Asking,
    Problem(String),
}

/// What each part's counter is called; a view that `watch`es one is drawn again when that part comes.
const PARTS: [&str; 14] = ["playback", "queue", "home", "search", "library", "likes", "lyrics", "settings", "downloads", "connect", "link", "account", "together", "connection"];

/// Everything the screens share. Copy: every field is a handle.
#[derive(Clone, Copy)]
pub struct Ctx {
    state: StoredValue<State>,
    ticks: [RwSignal<u32>; PARTS.len()],
    pub page: RwSignal<Page>,
    pub open: RwSignal<Option<Open>>,
    pub lyrics_tab: RwSignal<bool>,
    pub address: RwSignal<Option<String>>,
    pub start: RwSignal<Start>,
    pub notice: RwSignal<Option<(String, u64)>>,
    /// This computer's clock, every half second, for the position.
    pub clock: RwSignal<u64>,
    pub asked_lyrics: StoredValue<String>,
}

/// A JavaScript object from JSON, for `invoke`'s arguments.
fn args(value: Value) -> JsValue {
    js_sys::JSON::parse(&value.to_string()).unwrap_or(JsValue::NULL)
}

impl Ctx {
    fn new() -> Ctx {
        Ctx {
            state: StoredValue::new(State::default()),
            ticks: std::array::from_fn(|_| RwSignal::new(0)),
            page: RwSignal::new(Page::Home),
            open: RwSignal::new(None),
            lyrics_tab: RwSignal::new(false),
            address: RwSignal::new(None),
            start: RwSignal::new(Start::Waiting),
            notice: RwSignal::new(None),
            clock: RwSignal::new(0),
            asked_lyrics: StoredValue::new(String::new()),
        }
    }

    /// Draws the view this is called in again when the part `name` comes.
    pub fn watch(self, name: &str) {
        if let Some(i) = PARTS.iter().position(|p| *p == name) {
            self.ticks[i].get();
        }
    }

    fn bump(self, name: &str) {
        if let Some(i) = PARTS.iter().position(|p| *p == name) {
            self.ticks[i].update(|n| *n = n.wrapping_add(1));
        }
    }

    /// Reads the state; `watch` the parts read first.
    pub fn s<T>(self, read: impl FnOnce(&State) -> T) -> T {
        self.state.with_value(read)
    }

    /// One message from the app's Rust side: Noctorium's, as the wire has it, or `lost`.
    fn hear(self, text: &str) {
        let lost = serde_json::from_str::<Value>(text).is_ok_and(|m| m["kind"] == "lost");
        let news = if lost { Some(News::Lost) } else { news_in(text) };
        match news {
            Some(News::Notice(text, _)) => self.say(text),
            Some(News::Copy(text)) => copy(&text),
            Some(News::Sound { .. }) => {}
            Some(news) => self.take(news),
            None => {}
        }
    }

    fn take(self, news: News) {
        let was = self.s(|s| s.connected);
        self.state.update_value(|s| {
            s.apply(&news);
        });
        match &news {
            News::Part(name, _) => self.bump(name),
            _ => PARTS.iter().for_each(|p| self.bump(p)),
        }
        if was != self.s(|s| s.connected) {
            self.bump("connection");
        }
    }

    /// Everything so far, from the Rust side: for when these screens start after Noctorium has spoken.
    async fn hello(self) {
        let Some(text) = invoke("hello", JsValue::NULL).await.ok().and_then(|v| v.as_string()) else { return };
        let hello: Value = serde_json::from_str(&text).unwrap_or_default();
        self.address.set(hello["address"].as_str().map(str::to_string));
        if let Some(problem) = hello["problem"].as_str() {
            self.start.set(Start::Problem(problem.to_string()));
        } else if hello["asking"] == true {
            self.start.set(Start::Asking);
        }
        for (name, data) in hello["parts"].as_object().into_iter().flatten() {
            self.take(News::Part(name.clone(), data.clone()));
        }
    }

    /// The remote's entry screen's Connect: the address Noctorium shows under Control from a browser.
    pub fn connect(self, address: String) {
        leptos::task::spawn_local(async move {
            match invoke("connect", args(json!({ "address": address }))).await {
                Ok(_) => {
                    self.start.set(Start::Waiting);
                    self.hello().await;
                }
                Err(why) => self.say(why.as_string().unwrap_or_else(|| "Could not connect.".into())),
            }
        });
    }

    /// A command to Noctorium, as WIRE.md has it.
    pub fn send(self, kind: &str, fields: Value) {
        let mut command = if fields.is_object() { fields } else { json!({}) };
        command["type"] = json!(kind);
        let command = command.to_string();
        leptos::task::spawn_local(async move {
            if let Err(why) = invoke("send", args(json!({ "command": command }))).await {
                self.say(why.as_string().unwrap_or_default());
            }
        });
    }

    /// Plays `track` from `list`, as a click on a song in the app does.
    pub fn play(self, track: &Track, list: &[Track], origin: &str) {
        let list: Vec<Value> = list.iter().map(track_json).collect();
        self.send("play", json!({ "track": track_json(track), "list": list, "origin": origin }));
    }

    pub fn go(self, page: Page) {
        self.page.set(page);
    }

    pub fn open_playlist(self, key: &str) {
        self.send("openPlaylist", json!({ "key": key }));
        self.open.set(Some(Open::Service(key.into())));
        self.go(Page::Playlist);
    }

    pub fn open_local(self, id: &str) {
        self.send("openLocal", json!({ "id": id }));
        self.open.set(Some(Open::Local(id.into())));
        self.go(Page::Playlist);
    }

    /// A cover through Noctorium, which fetches it for the page.
    pub fn cover(self, artwork: Option<&str>) -> Option<String> {
        let artwork = artwork.filter(|a| !a.is_empty())?;
        self.address.with_untracked(|address| noctorium_client::cover_address(address.as_deref()?, artwork))
    }

    /// Something said for a few seconds over the page.
    pub fn say(self, text: String) {
        if text.is_empty() {
            return;
        }
        let id = now_ms();
        self.notice.set(Some((text, id)));
        set_timeout(
            move || {
                // Only the latest notice hides itself.
                if self.notice.with_untracked(|n| n.as_ref().is_some_and(|(_, at)| *at == id)) {
                    self.notice.set(None);
                }
            },
            Duration::from_secs(4),
        );
    }
}

/// Puts `text` on the clipboard, as Noctorium's Share asks.
pub fn copy(text: &str) {
    let clipboard = js_sys::Reflect::get(&js_sys::global(), &"navigator".into()).and_then(|n| js_sys::Reflect::get(&n, &"clipboard".into()));
    if let Ok(clipboard) = clipboard {
        if let Ok(write) = js_sys::Reflect::get(&clipboard, &"writeText".into()).map(js_sys::Function::from) {
            let _ = write.call1(&clipboard, &text.into());
        }
    }
}

/// 3:07, or 1:02:03.
pub fn time(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Home's greeting, by the hour, as the app says it.
pub fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        18..=22 => "Good evening",
        _ => "Still up",
    }
}

/// A colour from the wire, or `fallback` when it is not a plain `#rrggbb` (anything else could break out of the style).
fn colour<'a>(given: &'a str, fallback: &'a str) -> &'a str {
    let plain = given.len() == 7 && given.starts_with('#') && given[1..].chars().all(|c| c.is_ascii_hexdigit());
    if plain { given } else { fallback }
}

/// The theme's colours as the stylesheet's variables: Noctorium Night's until the settings part has come.
fn theme(state: &State) -> String {
    let c = &state.settings.colours;
    format!(
        "--bg:{};--panel:{};--card:{};--text:{};--sub:{};--accent:{};--on-accent:{}",
        colour(&c.background, "#000000"),
        colour(&c.panel, "#07050a"),
        colour(&c.card, "#15101c"),
        colour(&c.text, "#f8f4ff"),
        colour(&c.subtext, "#cfc5da"),
        colour(&c.accent, "#b47cff"),
        colour(c.on_accent.as_deref().unwrap_or(""), "#ffffff"),
    )
}

fn main() {
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let ctx = Ctx::new();
    provide_context(ctx);
    leptos::task::spawn_local(async move {
        let handler = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            let text = js_sys::Reflect::get(&event, &"payload".into()).ok().and_then(|p| p.as_string()).unwrap_or_default();
            ctx.hear(&text);
        });
        // Refused only if the window lacks core:event (src-tauri/capabilities): hello still shows what came so far.
        let _ = listen("noctorium", &handler).await;
        // Kept for as long as the window is open.
        handler.forget();
        ctx.hello().await;
    });
    set_interval(move || ctx.clock.set(now_ms()), Duration::from_millis(500));
    let style = move || {
        ctx.watch("settings");
        ctx.s(theme)
    };
    let body = move || {
        ctx.watch("connection");
        if ctx.s(|s| s.connected) {
            return pages::page(ctx, ctx.page.get());
        }
        match ctx.start.get() {
            Start::Asking => pages::remote(ctx),
            Start::Problem(why) => pages::message(&why),
            Start::Waiting => pages::message("Waiting for Noctorium…"),
        }
    };
    view! {
        <div class="app" style=style>
            <div class="body">
                {pages::rail(ctx)}
                <main class="content">{body}</main>
                {move || ctx.notice.get().map(|(text, _)| view! { <div class="notice" role="status">{text}</div> })}
            </div>
            {pages::bar(ctx)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_greeting_follows_the_hour_as_the_app_says_it() {
        assert_eq!(greeting(5), "Good morning");
        assert_eq!(greeting(12), "Good afternoon");
        assert_eq!(greeting(22), "Good evening");
        assert_eq!(greeting(3), "Still up");
    }

    #[test]
    fn times_read_as_the_player_bar_writes_them() {
        assert_eq!(time(187_000), "3:07");
        assert_eq!(time(3_723_000), "1:02:03");
    }

    #[test]
    fn only_plain_colours_reach_the_style() {
        assert_eq!(colour("#102030", "#000000"), "#102030");
        assert_eq!(colour("red;}*{x", "#000000"), "#000000");
    }
}
