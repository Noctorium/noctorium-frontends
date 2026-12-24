//! The screens, in the Kotlin app's order and layout. Each page `watch`es the parts it shows and is drawn again when
//! one comes; a page's own inputs sit outside those redraws, so typing keeps its place.

use crate::icons::icon;
use crate::{greeting, time, Ctx, Open, Page};
use leptos::prelude::*;
use noctorium_client::parts::{Playlist, Track};
use noctorium_client::track_json;
use serde_json::{json, Value};
use std::sync::Arc;
use wasm_bindgen::JsValue;

const FILTERS: [(&str, &str); 8] = [
    ("all", "All"),
    ("youtube_music", "YouTube Music"),
    ("soundcloud", "SoundCloud"),
    ("bandcamp", "Bandcamp"),
    ("spotify", "Spotify"),
    ("deezer", "Deezer"),
    ("tidal", "Tidal"),
    ("apple_music", "Apple Music"),
];
const MOODS: [(&str, &str); 7] =
    [("FOCUS", "Focus"), ("GYM", "Gym"), ("CHILL", "Chill"), ("PARTY", "Party"), ("SLEEP", "Sleep"), ("SAD", "Sad"), ("HAPPY", "Happy")];
/// The settings drawn here as switches: (the part's field and the command, which share a name; what it is called).
const SWITCHES: [(&str, &str); 7] = [
    ("autoplay", "Autoplay when the queue ends"),
    ("avoidRecent", "Autoplay avoids songs played lately"),
    ("keepQueue", "Keep the queue between runs"),
    ("skipNonMusic", "Skip the parts of videos that aren't music"),
    ("songCache", "Load whole songs ahead"),
    ("animations", "Animations"),
    ("discord", "Show what's playing on Discord"),
];

fn plural(count: usize, one: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {one}s") }
}

/// A service as the app names it.
pub fn provider_name(provider: &str) -> &str {
    match provider {
        "YOUTUBE_MUSIC" => "YouTube Music",
        "YOUTUBE_VIDEO" => "YouTube",
        "SOUNDCLOUD" => "SoundCloud",
        "SPOTIFY" => "Spotify",
        "BANDCAMP" => "Bandcamp",
        "APPLE_MUSIC" => "Apple Music",
        "DEEZER" => "Deezer",
        "TIDAL" => "Tidal",
        "LOCAL" => "Noctorium",
        other => other,
    }
}

/// A page with only something to say on it.
pub fn message(text: &str) -> AnyView {
    let text = text.to_string();
    view! { <div class="message">{text}</div> }.into_any()
}

fn spinner() -> AnyView {
    view! { <div class="spinner" role="progressbar" aria-label="Loading"></div> }.into_any()
}

/// A cover through Noctorium, `size` square; round for an artist.
fn cover(ctx: Ctx, artwork: Option<&str>, size: u32, round: bool) -> AnyView {
    let src = ctx.cover(artwork);
    let style = format!("width:{size}px;height:{size}px");
    view! {
        <span class="cover" class:round-cover=round style=style>
            {src.map(|src| view! { <img src=src alt="" loading="lazy"/> })}
        </span>
    }
    .into_any()
}

/// A round button with an icon; what it does is its tooltip and its name.
fn round(
    name: &'static str,
    tip: &'static str,
    on: impl Fn() -> bool + Send + Sync + 'static,
    act: impl Fn() + Send + Sync + 'static,
) -> AnyView {
    view! { <button class="round" class:on=on title=tip aria-label=tip on:click=move |_| act()>{icon(name)}</button> }.into_any()
}

fn button(text: &'static str, accent: bool, act: impl Fn() + Send + Sync + 'static) -> AnyView {
    view! { <button class="button" class:accent=accent on:click=move |_| act()>{text}</button> }.into_any()
}

fn chip(ctx: Ctx, title: &str, on: bool, kind: &'static str, fields: Value) -> AnyView {
    let title = title.to_string();
    view! { <button class="chip" class:on=on aria-pressed=on.to_string() on:click=move |_| ctx.send(kind, fields.clone())>{title}</button> }
        .into_any()
}

/// A song as a row: its cover, title and artists, and its length. `pick` is what a click does.
fn song_row(ctx: Ctx, track: &Track, on: bool, pick: impl Fn() + Send + Sync + 'static) -> AnyView {
    let (title, artists) = (track.title.clone(), track.artist_line.clone());
    let length = track.duration_ms.map(time).unwrap_or_default();
    view! {
        <button class="row song" class:on=on on:click=move |_| pick()>
            {cover(ctx, track.artwork_url.as_deref(), 44, false)}
            <span class="words"><span class="title">{title}</span><span class="subtle">{artists}</span></span>
            <span class="subtle">{length}</span>
        </button>
    }
    .into_any()
}

/// Songs that play from their list when clicked.
fn songs(ctx: Ctx, tracks: &[Track], origin: &str) -> AnyView {
    let all = Arc::new(tracks.to_vec());
    tracks
        .iter()
        .map(|track| {
            let (all, track2, origin) = (all.clone(), track.clone(), origin.to_string());
            song_row(ctx, track, false, move || ctx.play(&track2, &all, &origin))
        })
        .collect_view()
        .into_any()
}

fn card(ctx: Ctx, art: Option<&str>, title: &str, sub: &str, round: bool, pick: impl Fn() + Send + Sync + 'static) -> AnyView {
    let (title, sub) = (title.to_string(), sub.to_string());
    view! {
        <button class="card" on:click=move |_| pick()>
            {cover(ctx, art, 150, round)}
            <span class="title">{title}</span>
            <span class="subtle">{sub}</span>
        </button>
    }
    .into_any()
}

fn song_card(ctx: Ctx, track: &Track, list: &Arc<Vec<Track>>, origin: &str) -> AnyView {
    let (list, track2, origin) = (list.clone(), track.clone(), origin.to_string());
    card(ctx, track.artwork_url.as_deref(), &track.title, &track.artist_line, false, move || ctx.play(&track2, &list, &origin))
}

fn playlist_card(ctx: Ctx, playlist: &Playlist) -> AnyView {
    let key = playlist.key.clone();
    let sub = playlist.owner_name.clone().unwrap_or_default();
    card(ctx, playlist.artwork_url.as_deref(), &playlist.title, &sub, false, move || ctx.open_playlist(&key))
}

/// A titled row of cards, scrolled sideways, as Home's shelves are.
fn shelf(title: &str, subtitle: Option<&str>, items: Vec<AnyView>) -> AnyView {
    let title = title.to_string();
    let subtitle = subtitle.filter(|s| !s.is_empty()).map(str::to_string);
    view! {
        <section class="shelf">
            <h2>{title}</h2>
            {subtitle.map(|s| view! { <p class="subtle">{s}</p> })}
            <div class="cards">{items}</div>
        </section>
    }
    .into_any()
}

/// A text box that sends `kind` with its text in `field` on Enter.
fn entry(ctx: Ctx, placeholder: &'static str, text: String, kind: &'static str, field: &'static str) -> AnyView {
    view! {
        <input
            class="entry"
            type="text"
            placeholder=placeholder
            aria-label=placeholder
            value=text
            autofocus
            on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                if ev.key() == "Enter" {
                    let text = event_target_value(&ev).trim().to_string();
                    if !text.is_empty() {
                        let mut fields = serde_json::Map::new();
                        fields.insert(field.into(), json!(text));
                        ctx.send(kind, Value::Object(fields));
                    }
                }
            }
        />
    }
    .into_any()
}

pub fn page(ctx: Ctx, page: Page) -> AnyView {
    match page {
        Page::Home => home(ctx),
        Page::Search => search(ctx),
        Page::Link => link(ctx),
        Page::Library => library(ctx),
        Page::Playlist => playlist(ctx),
        Page::Downloads => downloads(ctx),
        Page::NowPlaying => now_playing(ctx),
        Page::Queue => queue(ctx),
        Page::Connect => connect(ctx),
        Page::Together => together(ctx),
        Page::Settings => settings(ctx),
    }
}

/// Whether Settings opens from Home, as the app's Settings button setting has it, or from the sidebar.
fn settings_on_home(ctx: Ctx) -> bool {
    ctx.s(|s| matches!(s.settings.settings_button.as_str(), "" | "home"))
}

/// The sidebar, as the app has it: the name and mark, the pages, PLAYING, PLAYLISTS, and Settings at the foot
/// when it is not on Home.
pub fn rail(ctx: Ctx) -> impl IntoView {
    let nav = move |page: Page, title: &'static str, name: &'static str| {
        let on = move || {
            let shown = ctx.page.get();
            shown == page || (shown == Page::Playlist && page == Page::Library)
        };
        view! { <button class="nav" class:on=on on:click=move |_| ctx.go(page)>{icon(name)}<span>{title}</span></button> }
    };
    let playlists = move || {
        ctx.watch("library");
        // Noctorium's own playlists first, then the services' (pinned, then liked), as the app's sidebar has them.
        let local: Vec<AnyView> = ctx.s(|s| s.library.local.clone()).into_iter().map(|p| {
            let art = p.artwork_url.clone().or_else(|| p.tracks.first().and_then(|t| t.artwork_url.clone()));
            let id = p.id.clone();
            view! {
                <button class="nav" on:click=move |_| ctx.open_local(&id)>
                    {cover(ctx, art.as_deref(), 26, false)}
                    <span>{p.title}</span>
                </button>
            }
            .into_any()
        }).collect();
        let lists: Vec<Playlist> = ctx.s(|s| s.sidebar_playlists().into_iter().cloned().collect());
        let services = lists.into_iter().map(|p| {
            let key = p.key.clone();
            view! {
                <button class="nav" on:click=move |_| ctx.open_playlist(&key)>
                    {cover(ctx, p.artwork_url.as_deref(), 26, false)}
                    <span>{p.title}</span>
                </button>
            }
            .into_any()
        });
        local.into_iter().chain(services).collect_view()
    };
    // The App icon setting: the winged one for CLASSIC, the new drawing otherwise.
    let mark = move || {
        ctx.watch("settings");
        if ctx.s(|s| s.settings.app_icon_style == "CLASSIC") { "noctorium-classic.png" } else { "noctorium.png" }
    };
    view! {
        <nav class="sidebar" aria-label="Noctorium">
            <div class="brand"><img src=mark alt="" width="28" height="28"/><span>"Noctorium"</span></div>
            {nav(Page::Home, "Home", "home")}
            {nav(Page::Search, "Search", "search")}
            {nav(Page::Link, "Paste link", "link")}
            {nav(Page::Library, "Library", "library")}
            {nav(Page::Downloads, "Downloads", "download")}
            <div class="group">"PLAYING"</div>
            {nav(Page::NowPlaying, "Now playing", "note")}
            {nav(Page::Queue, "Queue", "queue")}
            {nav(Page::Connect, "Connect", "connect")}
            {nav(Page::Together, "Listen together", "together")}
            <div class="group">"PLAYLISTS"</div>
            <div class="playlists">{playlists}</div>
            {move || { ctx.watch("settings"); (!settings_on_home(ctx)).then(|| nav(Page::Settings, "Settings", "settings")) }}
        </nav>
    }
}

/// Noctorium's Inline player bar: the controls, like, the song, the seek bar, and lyrics, queue and volume.
pub fn bar(ctx: Ctx) -> impl IntoView {
    let playing = move || {
        ctx.watch("playback");
        ctx.s(|s| s.playback.status == "playing")
    };
    let current = move || {
        ctx.watch("playback");
        ctx.watch("queue");
        ctx.s(|s| s.current().cloned())
    };
    let length = move || {
        ctx.watch("playback");
        ctx.s(|s| s.playback.duration_ms)
    };
    let at = move || {
        ctx.clock.get();
        ctx.watch("playback");
        ctx.s(|s| s.position_ms())
    };
    let repeat = move || {
        ctx.watch("queue");
        ctx.s(|s| s.queue.repeat.clone())
    };
    let liked = move || {
        ctx.watch("likes");
        current().is_some_and(|t| ctx.s(|s| s.is_liked(&t)))
    };
    let song = move || {
        let track = current();
        let art = track.as_ref().and_then(|t| t.artwork_url.clone());
        let title = track.as_ref().map_or_else(|| "Nothing playing".to_string(), |t| t.title.clone());
        let artists = track.map(|t| t.artist_line).unwrap_or_default();
        view! {
            {cover(ctx, art.as_deref(), 44, false)}
            <span class="words"><span class="title">{title}</span><span class="subtle">{artists}</span></span>
        }
    };
    let like = move || {
        if let Some(track) = current() {
            ctx.send("like", json!({ "track": track_json(&track) }));
        }
    };
    let shown = move |ms: u64| if length() > 0 { time(ms) } else { "–:––".to_string() };
    view! {
        <footer class="bar">
            {round("shuffle", "Shuffle", move || { ctx.watch("queue"); ctx.s(|s| s.queue.shuffle) }, move || ctx.send("shuffle", json!({}))) }
            {round("previous", "Previous", || false, move || ctx.send("previous", json!({})))}
            <button class="round big" title=move || if playing() { "Pause" } else { "Play" } aria-label=move || if playing() { "Pause" } else { "Play" }
                on:click=move |_| ctx.send("toggle", json!({}))>
                {move || icon(if playing() { "pause" } else { "play" })}
            </button>
            {round("next", "Next", || false, move || ctx.send("next", json!({})))}
            <button class="round" class:on=move || { let r = repeat(); r != "off" && !r.is_empty() } title="Repeat" aria-label="Repeat"
                on:click=move |_| ctx.send("repeat", json!({}))>
                {move || icon(if repeat() == "one" { "repeat-one" } else { "repeat" })}
            </button>
            {round("heart", "Like", liked, like)}
            <button class="plain song-now" on:click=move |_| ctx.go(Page::NowPlaying)>{song}</button>
            <span class="subtle time">{move || shown(at())}</span>
            <input class="seek" type="range" min="0" aria-label="Seek"
                max=move || length().max(1).to_string()
                prop:value=move || at().to_string()
                on:change=move |ev| {
                    if let Ok(ms) = event_target_value(&ev).parse::<f64>() {
                        ctx.send("seek", json!({ "positionMs": ms.max(0.0) as u64 }));
                    }
                }
            />
            <span class="subtle time">{move || shown(length())}</span>
            {round("lyrics", "Lyrics", || false, move || { ctx.lyrics_tab.set(true); ctx.go(Page::NowPlaying); })}
            {round("queue", "Queue", || false, move || ctx.go(Page::Queue))}
            {round("volume", "Mute", || false, move || ctx.send("mute", json!({})))}
            <input class="volume" type="range" min="0" max="1" step="0.01" aria-label="Volume"
                prop:value=move || { ctx.watch("playback"); ctx.s(|s| s.playback.volume).to_string() }
                on:input=move |ev| {
                    if let Ok(value) = event_target_value(&ev).parse::<f64>() {
                        ctx.send("volume", json!({ "value": value.clamp(0.0, 1.0) }));
                    }
                }
            />
        </footer>
    }
}

fn home(ctx: Ctx) -> AnyView {
    let body = move || {
        ctx.watch("home");
        ctx.watch("queue");
        ctx.watch("settings");
        let (home, radio) = ctx.s(|s| (s.home.clone(), s.queue.radio.clone().unwrap_or_default()));
        let hour = js_sys::Date::new_0().get_hours();
        let filter = if home.filter.is_empty() { "all".to_string() } else { home.filter.clone() };
        let filters = FILTERS.iter().map(|(id, title)| chip(ctx, title, filter.eq_ignore_ascii_case(id), "filter", json!({ "filter": id }))).collect_view();
        let moods = MOODS.iter().map(|(id, title)| chip(ctx, title, radio == format!("{title} radio"), "moodRadio", json!({ "mood": id }))).collect_view();
        let mut shelves = Vec::new();
        if !home.pinned.is_empty() {
            let list = Arc::new(home.pinned.clone());
            shelves.push(shelf("Pinned", Some("Kept here by you"), home.pinned.iter().map(|t| song_card(ctx, t, &list, "Pinned")).collect()));
        }
        if !home.recent.is_empty() {
            let list = Arc::new(home.recent.clone());
            shelves.push(shelf("Jump back in", Some("Where you left off"), home.recent.iter().map(|t| song_card(ctx, t, &list, "Jump back in")).collect()));
        }
        for section in &home.sections {
            let list = Arc::new(section.tracks.clone());
            let mut cards: Vec<AnyView> = section.playlists.iter().map(|p| playlist_card(ctx, p)).collect();
            cards.extend(section.tracks.iter().map(|t| song_card(ctx, t, &list, &section.title)));
            shelves.push(shelf(&section.title, section.subtitle.as_deref(), cards));
        }
        let empty = (home.sections.is_empty() && home.recent.is_empty())
            .then(|| if home.loading { spinner() } else { message("Nothing here yet. Play something, or sign in to a service in Noctorium.") });
        view! {
            <div class="head">
                <h1 class="grow">{greeting(hour)}</h1>
                {settings_on_home(ctx).then(|| round("settings", "Settings", || false, move || ctx.go(Page::Settings)))}
                // The year in review, through December as the app has it.
                {(js_sys::Date::new_0().get_month() == 11).then(|| view! { <button class="chip" on:click=move |_| ctx.send("showWindow", json!({ "page": "year" }))>"Your year"</button> })}
                {account(ctx)}
            </div>
            <div class="chips wrap">{filters}</div>
            <div class="chips wrap">{moods}</div>
            {shelves}
            {home.error.map(|e| view! { <p class="subtle">{e}</p> })}
            {empty}
        }
    };
    view! { <div class="page">{body}</div> }.into_any()
}

/// The account's picture, which opens a choice of what Noctorium's own window shows of it.
fn account(ctx: Ctx) -> AnyView {
    ctx.watch("account");
    let picture = ctx.s(|s| s.account_picture().map(str::to_string));
    let face = if picture.is_some() { cover(ctx, picture.as_deref(), 36, true) } else { icon("person").into_any() };
    let open = RwSignal::new(false);
    let entry = move |text: &'static str, page: &'static str| {
        view! { <button on:click=move |_| { open.set(false); ctx.send("showWindow", json!({ "page": page })); }>{text}</button> }
    };
    view! {
        <div class="menu">
            <button class="round" title="Your account" aria-label="Your account" on:click=move |_| open.update(|o| *o = !*o)>{face}</button>
            {move || open.get().then(|| view! { <div class="menu-list">{entry("Account", "account")}{entry("Year in review", "year")}</div> })}
        </div>
    }
    .into_any()
}

fn search(ctx: Ctx) -> AnyView {
    let query = ctx.s(|s| s.search.query.clone());
    let results = move || {
        ctx.watch("search");
        let search = ctx.s(|s| s.search.clone());
        let kind = if search.kind.is_empty() { "MUSIC".to_string() } else { search.kind.clone() };
        let kinds = [("MUSIC", "Everything"), ("PLAYLISTS", "Playlists"), ("LYRICS", "Lyrics")]
            .iter()
            .map(|(id, title)| chip(ctx, title, kind == *id, "searchKind", json!({ "kind": id })))
            .collect_view();
        let artists = (!search.artists.is_empty()).then(|| {
            let cards = search
                .artists
                .iter()
                .map(|a| {
                    let (provider, name) = (a.provider.clone(), a.name.clone());
                    card(ctx, None, &a.name, "Artist", true, move || {
                        ctx.send("openArtist", json!({ "provider": provider, "name": name }));
                        ctx.open.set(None);
                        ctx.go(Page::Playlist);
                    })
                })
                .collect();
            shelf("Artists", None, cards)
        });
        let tracks = (!search.tracks.is_empty()).then(|| view! { <h2>"Songs"</h2><div class="list">{songs(ctx, &search.tracks, "Search")}</div> });
        let playlists = (!search.playlists.is_empty()).then(|| shelf("Playlists and albums", None, search.playlists.iter().map(|p| playlist_card(ctx, p)).collect()));
        let idle = (search.query.is_empty() && !search.loading).then(|| message("Find something to play\nEvery service at once — or paste a link from any of them."));
        view! {
            <div class="chips">{kinds}</div>
            {search.loading.then(spinner)}
            {artists}
            {tracks}
            {playlists}
            {idle}
        }
    };
    view! {
        <div class="page">
            <h1>"Search"</h1>
            {entry(ctx, "Artists, songs, albums and playlists, or !ytm, !sc, !sp, !bc, !am, !dz, !td for one service", query, "search", "query")}
            {results}
        </div>
    }
    .into_any()
}

fn link(ctx: Ctx) -> AnyView {
    let said = move || {
        ctx.watch("link");
        ctx.s(|s| s.raw.get("link").and_then(|l| l["message"].as_str().map(str::to_string))).map(|said| view! { <p class="subtle">{said}</p> })
    };
    view! {
        <div class="page">
            <h1>"Paste a link"</h1>
            <p class="subtle">"A song, an album or a playlist from YouTube Music, YouTube, SoundCloud, Bandcamp, Spotify, Apple Music, Deezer or Tidal. It plays as soon as it is pasted."</p>
            {entry(ctx, "https://music.youtube.com/watch?v=…", String::new(), "openLink", "text")}
            {said}
        </div>
    }
    .into_any()
}

/// A playlist as the Library lists it: cover, title, its line, and the pin.
fn library_row(ctx: Ctx, art: Option<&str>, title: &str, line: &str, pin_key: &str, pinned: bool, pick: impl Fn() + Send + Sync + 'static) -> AnyView {
    let (title, line, key) = (title.to_string(), line.to_string(), pin_key.to_string());
    let tip = if pinned { "Unpin" } else { "Pin to the top" };
    view! {
        <div class="row library-row">
            <button class="plain open" on:click=move |_| pick()>
                {cover(ctx, art, 52, false)}
                <span class="words"><span class="title">{title}</span><span class="subtle">{line}</span></span>
            </button>
            <button class="round" class:on=pinned title=tip aria-label=tip on:click=move |_| ctx.send("togglePin", json!({ "key": key }))>{icon("pin")}</button>
        </div>
    }
    .into_any()
}

fn library(ctx: Ctx) -> AnyView {
    let body = move || {
        ctx.watch("library");
        let library = ctx.s(|s| s.library.clone());
        let pinned = |key: &str| library.pinned.iter().position(|k| k == key).unwrap_or(usize::MAX);
        let liked: Vec<AnyView> = library
            .playlists
            .iter()
            .filter(|p| p.liked)
            .map(|p| {
                let key = p.key.clone();
                let count = p.track_count.map(|n| format!("  ·  {}", plural(n as usize, "song"))).unwrap_or_default();
                let line = format!("{}{count}", provider_name(&p.provider));
                let title = p.title.clone();
                view! {
                    <button class="liked" on:click=move |_| ctx.open_playlist(&key)>
                        <span class="liked-icon">{icon("heart")}</span>
                        <span class="words"><span class="title-2">{title}</span><span>{line}</span></span>
                        {icon("play")}
                    </button>
                }
                .into_any()
            })
            .collect();
        let mut local = library.local.clone();
        local.sort_by_key(|p| pinned(&format!("local:{}", p.id)));
        let local_rows: Vec<AnyView> = local
            .iter()
            .map(|p| {
                let key = format!("local:{}", p.id);
                let line = format!("{} • made in Noctorium", plural(p.tracks.len(), "track"));
                let art = p.artwork_url.clone().or_else(|| p.tracks.first().and_then(|t| t.artwork_url.clone()));
                let id = p.id.clone();
                library_row(ctx, art.as_deref(), &p.title, &line, &key, pinned(&key) != usize::MAX, move || ctx.open_local(&id))
            })
            .collect();
        let mut lists: Vec<&Playlist> = library.playlists.iter().filter(|p| !p.liked).collect();
        lists.sort_by_key(|p| pinned(&p.key));
        let rows: Vec<AnyView> = lists
            .iter()
            .map(|p| {
                let line = [p.owner_name.clone(), p.track_count.map(|n| plural(n as usize, "track"))].into_iter().flatten().collect::<Vec<_>>().join(" • ");
                let line = if line.is_empty() { provider_name(&p.provider).to_string() } else { line };
                let key = p.key.clone();
                library_row(ctx, p.artwork_url.as_deref(), &p.title, &line, &p.key, pinned(&p.key) != usize::MAX, move || ctx.open_playlist(&key))
            })
            .collect();
        let empty = if library.loading && lists.is_empty() {
            Some(spinner())
        } else if lists.is_empty() && local.is_empty() && liked.is_empty() {
            Some(message("No playlists yet\nPlaylists you own on a connected service appear here."))
        } else {
            None
        };
        let label = (!local.is_empty()).then(|| view! { <div class="group">"From your accounts and links"</div> });
        view! {
            {library.error.map(|e| view! { <p class="subtle">{e}</p> })}
            <div class="liked-cards">{liked}</div>
            {local_rows}
            {label}
            {rows}
            {empty}
        }
    };
    let naming = RwSignal::new(false);
    view! {
        <div class="page">
            <div class="head">
                <div class="words">
                    <h1>"Your library"</h1>
                    <p class="subtle">"Playlists you made or imported here, and playlists from your accounts and the links you follow."</p>
                </div>
                {button("New playlist", true, move || naming.update(|n| *n = !*n))}
                {button("Paste link", false, move || ctx.go(Page::Link))}
                {round("refresh", "Reload playlists", || false, move || ctx.send("refreshLibrary", json!({ "force": true })))}
            </div>
            {move || naming.get().then(|| view! {
                <input class="entry" autofocus aria-label="The new playlist's name" placeholder="The playlist's name, then Enter"
                    on:keydown=move |ev: leptos::ev::KeyboardEvent| match ev.key().as_str() {
                        "Enter" => {
                            let title = event_target_value(&ev).trim().to_string();
                            if !title.is_empty() {
                                ctx.send("createPlaylist", json!({ "title": title }));
                                naming.set(false);
                            }
                        }
                        "Escape" => naming.set(false),
                        _ => {}
                    } />
            })}
            {body}
        </div>
    }
    .into_any()
}

fn playlist(ctx: Ctx) -> AnyView {
    let body = move || {
        ctx.watch("library");
        let library = ctx.s(|s| s.library.clone());
        let open = ctx.open.get_untracked();
        // The local playlist, the service one, or an artist (opened from Search: no key of ours).
        let (title, art, line, tracks, round_art, play) = match &open {
            Some(Open::Local(id)) => match library.open_local.as_ref().filter(|p| &p.id == id).or_else(|| library.local.iter().find(|p| &p.id == id)) {
                Some(p) => (
                    p.title.clone(),
                    p.artwork_url.clone().or_else(|| p.tracks.first().and_then(|t| t.artwork_url.clone())),
                    format!("{} • made in Noctorium", plural(p.tracks.len(), "track")),
                    p.tracks.clone(),
                    false,
                    ("playLocal", json!({ "id": id })),
                ),
                None => return if library.open_loading { spinner() } else { message("This playlist is not open.") },
            },
            _ => match library.open.as_ref() {
                Some(p) => {
                    let tracks = p.tracks.clone().unwrap_or_default();
                    let artist = library.artist.as_ref().filter(|a| a.name == p.title);
                    let count = p.track_count.map_or(tracks.len(), |n| n as usize);
                    let line = [Some(provider_name(&p.provider).to_string()), p.owner_name.clone(), Some(plural(count, "track"))]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" • ");
                    let art = artist.and_then(|a| a.picture.clone()).or_else(|| p.artwork_url.clone()).or_else(|| tracks.first().and_then(|t| t.artwork_url.clone()));
                    (p.title.clone(), art, line, tracks, artist.is_some(), ("playPlaylist", json!({ "key": p.key })))
                }
                None => {
                    return if library.open_loading {
                        spinner()
                    } else {
                        message("This playlist is not open. It may have been deleted, or the library is still loading.")
                    }
                }
            },
        };
        let (kind, fields) = play;
        let with = move |name: &str, value: Value| {
            let mut fields = fields.clone();
            fields[name] = value;
            fields
        };
        let (all, shuffled) = (with("shuffle", json!(false)), with("shuffle", json!(true)));
        let artist = library.artist.clone().filter(|a| a.name == title);
        let about = artist.as_ref().and_then(|a| a.about.clone()).map(|about| view! { <p class="subtle about">{about}</p> });
        let rows: Vec<AnyView> = artist.map(|a| a.rows.iter().map(|row| shelf(&row.title, None, row.playlists.iter().map(|p| playlist_card(ctx, p)).collect())).collect()).unwrap_or_default();
        let list: Vec<AnyView> = tracks
            .iter()
            .map(|track| {
                let command = with("startAt", json!(track.key));
                song_row(ctx, track, false, move || ctx.send(kind, command.clone()))
            })
            .collect();
        view! {
            <div class="hero">
                {cover(ctx, art.as_deref(), 160, round_art)}
                <div class="words">
                    <h1>{title}</h1>
                    <p class="subtle">{line}</p>
                    <div class="buttons">
                        {button("Play all", true, move || ctx.send(kind, all.clone()))}
                        {button("Shuffle", false, move || ctx.send(kind, shuffled.clone()))}
                    </div>
                </div>
            </div>
            {library.open_error.map(|e| view! { <p class="subtle">{e}</p> })}
            {about}
            {rows}
            <div class="list">{list}</div>
            {library.open_loading.then(spinner)}
        }
        .into_any()
    };
    let back = move || {
        let local = matches!(ctx.open.get_untracked(), Some(Open::Local(_)));
        ctx.send(if local { "closeLocal" } else { "closePlaylist" }, json!({}));
        ctx.go(Page::Library);
    };
    view! { <div class="page">{round("back", "Back to library", || false, back)}{body}</div> }.into_any()
}

fn downloads(ctx: Ctx) -> AnyView {
    let body = move || {
        ctx.watch("downloads");
        let downloads = ctx.s(|s| s.downloads.clone());
        let play = (!downloads.entries.is_empty()).then(|| button("Play all", true, move || ctx.send("playDownloads", json!({}))));
        let active = downloads
            .active
            .iter()
            .map(|job| {
                let (title, detail) = (job.track.title.clone(), job.detail.clone().unwrap_or_else(|| job.stage.clone()));
                let progress = f64::from(job.progress.clamp(0.0, 1.0)).to_string();
                view! { <div class="row job"><span class="title">{title}</span><span class="subtle">{detail}</span><progress max="1" value=progress></progress></div> }
            })
            .collect_view();
        let entries = downloads
            .entries
            .iter()
            .map(|entry| {
                let key = entry.track.key.clone();
                song_row(ctx, &entry.track, false, move || ctx.send("playDownloads", json!({ "startAt": key })))
            })
            .collect_view();
        let empty = (downloads.entries.is_empty() && downloads.active.is_empty())
            .then(|| message("Nothing downloaded yet\nDownload a song or a playlist in Noctorium to keep it on this computer."));
        view! {
            <div class="head"><h1 class="grow">"Downloads"</h1>{play}</div>
            {downloads.message.map(|m| view! { <p class="subtle">{m}</p> })}
            {active}
            <div class="list">{entries}</div>
            {empty}
        }
    };
    view! { <div class="page">{body}</div> }.into_any()
}

fn now_playing(ctx: Ctx) -> AnyView {
    // The song and whether it plays: Now playing is drawn again when they change, not with every position.
    let mark = Memo::new(move |_| {
        ctx.watch("playback");
        ctx.watch("queue");
        ctx.s(|s| (s.current().cloned(), s.playback.status.clone(), s.playback.error.clone()))
    });
    let body = move || {
        ctx.watch("likes");
        let (track, status, error) = mark.get();
        let Some(track) = track else { return message("Nothing playing\nFind something on Home or in Search, and it plays here.") };
        let playing = status == "playing";
        let error = error.filter(|_| status == "error");
        let liked = ctx.s(|s| s.is_liked(&track));
        let (liking, title, artists) = (track.clone(), track.title.clone(), track.artist_line.clone());
        let asked = track_json(&track);
        let tab = move |text: &'static str, lyrics: bool| {
            let asking = asked.clone();
            view! {
                <button class="chip" class:on=move || ctx.lyrics_tab.get() == lyrics on:click=move |_| {
                    ctx.lyrics_tab.set(lyrics);
                    if lyrics {
                        ctx.send("lyrics", json!({ "track": asking }));
                    }
                }>{text}</button>
            }
        };
        let tabs = view! { {tab("Up next", false)}{tab("Lyrics", true)} };
        let song = track.clone();
        let panel = move || if ctx.lyrics_tab.get() { lyrics(ctx, &song) } else { up_next(ctx) };
        view! {
            // Side by side, the app's default layout: the record on the left, the queue or the lyrics beside it.
            <div class="page now-playing">
                <div class="record">
                    {cover(ctx, track.artwork_url.as_deref(), 360, false)}
                    <h1>{title}</h1>
                    <p class="subtle">{artists}</p>
                    <div class="controls">
                        {round("heart", "Like", move || liked, move || ctx.send("like", json!({ "track": track_json(&liking) })))}
                        {round("previous", "Previous", || false, move || ctx.send("previous", json!({})))}
                        <button class="round big" title=if playing { "Pause" } else { "Play" } aria-label=if playing { "Pause" } else { "Play" }
                            on:click=move |_| ctx.send("toggle", json!({}))>{icon(if playing { "pause" } else { "play" })}</button>
                        {round("next", "Next", || false, move || ctx.send("next", json!({})))}
                        {round("follow", "Follow the artist", || false, move || ctx.send("follow", json!({})))}
                    </div>
                    {error.map(|e| view! { <p class="subtle">{e}</p> })}
                </div>
                <div class="panel">
                    <div class="chips">{tabs}</div>
                    <div class="panel-body">{panel}</div>
                </div>
            </div>
        }
        .into_any()
    };
    view! { {body} }.into_any()
}

fn lyrics(ctx: Ctx, track: &Track) -> AnyView {
    ctx.watch("lyrics");
    let lyrics = ctx.s(|s| s.lyrics.clone());
    let ours = lyrics.track_key.as_deref().is_some_and(|k| k.split('|').next() == Some(track.key.as_str()));
    // Asked once per song, so a reply that is not for it cannot ask again and again.
    if !ours && !lyrics.loading && ctx.asked_lyrics.with_value(|k| *k != track.key) {
        ctx.asked_lyrics.set_value(track.key.clone());
        ctx.send("lyrics", json!({ "track": track_json(track) }));
    }
    let source = lyrics
        .sources
        .iter()
        .find(|s| Some(&s.provider) == lyrics.selected.as_ref() && !s.lines.is_empty())
        .or_else(|| lyrics.sources.iter().find(|s| !s.lines.is_empty()))
        .filter(|_| ours)
        .cloned();
    match source {
        Some(source) => {
            let starts: Arc<Vec<Option<u64>>> = Arc::new(source.lines.iter().map(|l| l.start_ms).collect());
            let lines = source
                .lines
                .iter()
                .enumerate()
                .map(|(i, line)| {
                    let starts = starts.clone();
                    // The sung line, lit as the song plays.
                    let now = move || {
                        ctx.clock.get();
                        let at = ctx.s(|s| s.position_ms());
                        starts.iter().rposition(|s| s.is_some_and(|s| s <= at)) == Some(i)
                    };
                    let now = Memo::new(move |_| now());
                    let node = NodeRef::<leptos::html::P>::new();
                    // The lyrics follow the song, as the app's do: the line just lit comes to the middle.
                    Effect::new(move |_| {
                        if let (true, Some(node)) = (now.get(), node.get()) {
                            scroll_to_middle(&node);
                        }
                    });
                    let text = line.text.clone();
                    view! { <p class="lyric" class:now=now node_ref=node>{text}</p> }
                })
                .collect_view();
            view! { {lines}{source.attribution.map(|by| view! { <p class="subtle">{by}</p> })} }.into_any()
        }
        None if lyrics.loading || !ours => spinner(),
        None => message(lyrics.error.as_deref().unwrap_or("No lyrics for this song")),
    }
}

/// `element.scrollIntoView({ block: "center", behavior: "smooth" })`, through js_sys: web-sys has no options for it here.
fn scroll_to_middle(element: &JsValue) {
    let options = js_sys::JSON::parse(r#"{"block":"center","behavior":"smooth"}"#).unwrap_or(JsValue::UNDEFINED);
    if let Ok(scroll) = js_sys::Reflect::get(element, &"scrollIntoView".into()).map(js_sys::Function::from) {
        let _ = scroll.call1(element, &options);
    }
}

fn autoplay_label(from: Option<&str>) -> String {
    from.map(|f| format!("Autoplay · {f}")).unwrap_or_else(|| "Autoplay".into())
}

fn up_next(ctx: Ctx) -> AnyView {
    ctx.watch("queue");
    let queue = ctx.s(|s| s.queue.clone());
    let start = usize::try_from(queue.current_index + 1).unwrap_or(0);
    let upcoming = queue
        .tracks
        .iter()
        .enumerate()
        .skip(start)
        .map(|(i, t)| song_row(ctx, t, false, move || ctx.send("jump", json!({ "index": i }))))
        .collect_view();
    let suggestions = (!queue.suggestions.is_empty()).then(|| {
        let label = autoplay_label(queue.suggestions_from.as_deref());
        view! { <div class="group">{label}</div>{queue.suggestions.iter().map(|t| song_row(ctx, t, false, || {})).collect_view()} }
    });
    let empty = (queue.tracks.len() <= start && queue.suggestions.is_empty()).then(|| message("The queue is empty"));
    view! { <div class="list">{upcoming}</div>{suggestions}{empty} }.into_any()
}

fn queue(ctx: Ctx) -> AnyView {
    let body = move || {
        ctx.watch("queue");
        let queue = ctx.s(|s| s.queue.clone());
        let rows = queue
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                view! {
                    <div class="queue-row">
                        {song_row(ctx, t, i as i32 == queue.current_index, move || ctx.send("jump", json!({ "index": i })))}
                        {round("close", "Remove from the queue", || false, move || ctx.send("removeQueue", json!({ "index": i })))}
                    </div>
                }
            })
            .collect_view();
        let suggestions = (!queue.suggestions.is_empty()).then(|| {
            let label = autoplay_label(queue.suggestions_from.as_deref());
            view! { <div class="group">{label}</div>{queue.suggestions.iter().map(|t| song_row(ctx, t, false, || {})).collect_view()} }
        });
        view! {
            {queue.origin.map(|o| view! { <p class="subtle">{format!("Playing from {o}")}</p> })}
            <div class="list">{rows}</div>
            {suggestions}
            {queue.tracks.is_empty().then(|| message("The queue is empty\nPlay something and what's next shows here."))}
        }
    };
    view! {
        <div class="page">
            <div class="head">
                <h1 class="grow">"Queue"</h1>
                {button("Shuffle what's next", false, move || ctx.send("shuffleUpcoming", json!({})))}
                {button("Clear what's next", false, move || ctx.send("clearUpcoming", json!({})))}
            </div>
            {body}
        </div>
    }
    .into_any()
}

fn connect(ctx: Ctx) -> AnyView {
    let body = move || {
        ctx.watch("connect");
        let connect = ctx.s(|s| s.connect.clone());
        if !connect.available {
            return message("Noctorium Connect isn't available here.");
        }
        let target = connect.target.clone();
        let devices = connect
            .devices
            .iter()
            .map(|d| {
                let (id, name) = (d.id.clone(), d.name.clone());
                let on = target.as_ref().is_some_and(|t| t.id == d.id);
                let kind = if d.kind.eq_ignore_ascii_case("phone") { "Phone" } else { "Computer" };
                view! {
                    <button class="row device" class:on=on on:click=move |_| ctx.send("playOn", json!({ "id": id }))>
                        {icon("connect")}<span class="words"><span class="title">{name}</span><span class="subtle">{kind}</span></span>
                    </button>
                }
            })
            .collect_view();
        let playing_on = target.map(|t| {
            view! {
                <h2>{format!("Playing on {}", t.name)}</h2>
                {button("Bring it back here", true, move || ctx.send("bringBack", json!({})))}
            }
        });
        view! {
            <p class="subtle">{format!("This device: {}", connect.this_device)}</p>
            {playing_on}
            {connect.controlled_by.map(|by| view! { <p class="subtle">{format!("Controlled by {by}")}</p> })}
            <h2>"Devices"</h2>
            <div class="list">{devices}</div>
            {connect.devices.is_empty().then(|| message("No other devices found\nOpen Noctorium on another device on this network."))}
        }
        .into_any()
    };
    view! { <div class="page"><h1>"Connect"</h1>{body}</div> }.into_any()
}

/// A room where everyone hears the same song at the same moment.
fn together(ctx: Ctx) -> AnyView {
    let part = move |name: &str| ctx.s(|s| s.raw.get(name).cloned().unwrap_or(Value::Null));
    let copying = move |text: &'static str, accent: bool, link: String| {
        button(text, accent, move || {
            crate::copy(&link);
            ctx.say("Link copied".into());
        })
    };
    let body = move || {
        ctx.watch("together");
        ctx.watch("account");
        let room = part("together");
        let words = |key: &str| room[key].as_str().unwrap_or_default().to_string();
        let said = view! {
            <p class="subtle">{words("says")}</p>
            {room["message"].as_str().map(|m| view! { <p role="status">{m.to_string()}</p> })}
        };
        if room["code"].is_null() {
            if part("account")["signedIn"] != true {
                return view! {
                    {said}
                    <p>"Rooms are for people with a Noctorium account."</p>
                    <div class="head">{button("Sign in in Noctorium", true, move || ctx.send("showWindow", json!({ "page": "account" })))}</div>
                }
                .into_any();
            }
            let busy = room["busy"] == true;
            return view! {
                {said}
                <h2>"Start a room"</h2>
                <p class="subtle">"What is playing now comes with you."</p>
                <div class="head">
                    {if busy { spinner() } else { button("Start", true, move || ctx.send("startRoom", json!({}))) }}
                </div>
                <h2>"Join a room"</h2>
                <input class="entry" autocomplete="off" spellcheck="false" aria-label="Room code or link" placeholder="Its code or link, then Enter" disabled=busy
                    on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                        let code = event_target_value(&ev).trim().to_string();
                        if ev.key() == "Enter" && !code.is_empty() {
                            ctx.send("joinRoom", json!({ "code": code }));
                        }
                    }/>
            }
            .into_any();
        }
        let switches = (room["isHost"] == true).then(|| {
            [
                ("Everyone has the controls", "Off: only you can play, pause and skip. Anyone can still add songs.", "everyone", "roomForEveryone"),
                ("Party", "Friends with a Noctorium account add songs from their phone's browser, no app needed.", "party", "roomParty"),
            ]
            .into_iter()
            .map(|(title, about, field, kind)| {
                let on = room[field] == true;
                view! {
                    <label class="row switch-row">
                        <span class="words grow"><span class="title">{title}</span><span class="subtle">{about}</span></span>
                        <input type="checkbox" role="switch" class="switch" checked=on
                            on:change=move |ev| ctx.send(kind, json!({ "on": event_target_checked(&ev) }))/>
                    </label>
                }
            })
            .collect_view()
        });
        let members = room["members"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| {
                view! {
                    <div class="row">
                        {cover(ctx, m["avatar"].as_str(), 36, true)}
                        <span class="words grow"><span class="title">{m["name"].as_str().unwrap_or_default().to_string()}</span></span>
                        {(m["host"] == true).then(|| view! { <span class="subtle">"Host"</span> })}
                    </div>
                }
            })
            .collect_view();
        let link = words("link");
        view! {
            {said}
            <h2>{words("code")}</h2>
            <div class="head">
                {(!link.is_empty()).then(|| copying("Copy link", true, link))}
                {button("Leave", false, move || ctx.send("leaveRoom", json!({})))}
            </div>
            <div class="list">{switches}</div>
            <div class="head">{room["partyLink"].as_str().map(|l| copying("Copy the party's link", false, l.to_string()))}</div>
            <h2>"Listening"</h2>
            <div class="list">{members}</div>
        }
        .into_any()
    };
    view! { <div class="page"><h1>"Listen together"</h1>{body}</div> }.into_any()
}

fn settings(ctx: Ctx) -> AnyView {
    let body = move || {
        ctx.watch("settings");
        let raw = ctx.s(|s| s.raw.get("settings").cloned().unwrap_or(Value::Null));
        let current = raw["theme"].as_str().unwrap_or_default().to_string();
        let themes = raw["themes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| Some((t["name"].as_str()?.to_string(), t["title"].as_str()?.to_string())))
            .map(|(name, title)| chip(ctx, &title, name == current, "theme", json!({ "name": name })))
            .collect_view();
        let switches = SWITCHES
            .iter()
            .filter_map(|(field, title)| {
                let on = raw[*field].as_bool()?;
                let field = *field;
                Some(view! {
                    <label class="row switch-row">
                        <span class="grow">{*title}</span>
                        <input type="checkbox" role="switch" class="switch" checked=on
                            on:change=move |ev| ctx.send(field, json!({ "on": event_target_checked(&ev) }))/>
                    </label>
                })
            })
            .collect_view();
        let version = raw["version"].as_str().map(|v| format!("Noctorium {v} · Noctorium Tauri {}", env!("CARGO_PKG_VERSION")));
        view! {
            <h2>"Theme"</h2>
            <div class="chips wrap">{themes}</div>
            <h2>"Playing"</h2>
            <div class="list">{switches}</div>
            {version.map(|v| view! { <p class="subtle">{v}</p> })}
        }
    };
    view! {
        <div class="page">
            <h1>"Settings"</h1>
            <div class="head">
                <p class="subtle">"The same settings as Noctorium's. Sign-ins and the rest are in the app."</p>
                {button("Open in Noctorium", false, move || ctx.send("showWindow", json!({ "page": "SETTINGS" })))}
            </div>
            {body}
        </div>
    }
    .into_any()
}

/// Opened on its own: a remote control for Noctorium on this computer, from the address its Control from a browser shows.
pub fn remote(ctx: Ctx) -> AnyView {
    view! {
        <div class="page remote">
            <img src="noctorium.png" alt="" width="96" height="96"/>
            <h1>"Noctorium remote"</h1>
            <label for="address">"Address of the Noctorium to control"</label>
            <p class="subtle" id="hint">"In Noctorium, turn on Settings › Control from a browser and copy the address it shows."</p>
            <input id="address" class="entry" type="url" autocomplete="off" spellcheck="false" autofocus
                placeholder="http://localhost:7320/?key=…" aria-describedby="hint"
                on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                    if ev.key() == "Enter" {
                        ctx.connect(event_target_value(&ev).trim().to_string());
                    }
                }/>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_services_read_as_words() {
        assert_eq!(plural(1, "song"), "1 song");
        assert_eq!(plural(3, "track"), "3 tracks");
        assert_eq!(provider_name("YOUTUBE_MUSIC"), "YouTube Music");
        assert_eq!(autoplay_label(Some("Focus radio")), "Autoplay · Focus radio");
    }
}
