//! The pages, each after its Kotlin desktop counterpart (`NoctoriumApp.kt`, `NowPlayingLayouts.kt`,
//! `PlaybackQueueUi.kt`, `ConnectTab.kt`, `Downloads.kt`), drawn from Noctorium's state alone.

use crate::app::{avatar, icon_button, Page, View};
use crate::icons::Icon;
use crate::look::{self, Look};
use crate::now::{self, small_row};
use crate::playlists::{self, item, Dialog};
use crate::widgets::{self, back, card, chip, chip_with, cover, empty, is_artist, page_heading, pill, playlist_line, primary, secondary, section_heading, shelf, title, track_row, Card};
use crate::{bars, clock, look::corner, marks, year};
use eframe::egui::{self, vec2, Align, Layout, RichText, Sense, Stroke, Ui};
use noctorium_client::parts::{LocalPlaylist, Playlist, Track};
use noctorium_client::State;
use serde_json::{json, Value};

pub fn show(ui: &mut Ui, view: &mut View, state: &State) {
    match view.page {
        Page::NowPlaying => now::now_playing(ui, view, state),
        Page::Queue => queue(ui, view, state),
        page => {
            egui::ScrollArea::vertical().id_salt(page.label()).auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(ui.available_width());
                match page {
                    Page::Home => home(ui, view, state),
                    Page::Search => search(ui, view, state),
                    Page::Link => link(ui, view, state),
                    Page::Library => library(ui, view, state),
                    Page::Downloads => downloads(ui, view, state),
                    Page::Connect => connect(ui, view, state),
                    Page::Year => year::show(ui, view, state),
                    Page::Account => crate::social::account(ui, view, state),
                    Page::Together => crate::social::together(ui, view, state),
                    _ => crate::settings::show(ui, view, state),
                }
                ui.add_space(36.0 + view.foot);
            });
        }
    }
}

// ------------------------------------------------------------------------------------------------------- Home

const FILTERS: [(&str, &str); 8] = [
    ("ALL", "All"),
    ("YOUTUBE_MUSIC", "YouTube Music"),
    ("SOUNDCLOUD", "SoundCloud"),
    ("BANDCAMP", "Bandcamp"),
    ("SPOTIFY", "Spotify"),
    ("DEEZER", "Deezer"),
    ("TIDAL", "Tidal"),
    ("APPLE_MUSIC", "Apple Music"),
];

const MOODS: [(&str, &str); 7] =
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

fn local_hour() -> u32 {
    use chrono::Timelike;
    chrono::Local::now().hour()
}

fn home(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let home = &state.home;
    ui.add_space(28.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(greeting(local_hour())).font(look::bold(32.0)).color(look.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let account = avatar(ui, view, state, 36.0);
            egui::Popup::menu(&account).show(|ui| {
                for (name, page) in [("Your account", Page::Account), ("Listen together", Page::Together), ("Year in review", Page::Year)] {
                    item(ui, name, || view.page = page);
                }
                item(ui, "Stats", || view.send("showWindow", json!({ "page": "account" })));
                item(ui, "Keyboard shortcuts", || view.dialog = Some(Dialog::Keys));
            });
            ui.add_space(6.0);
            let on_home = matches!(state.settings.settings_button.as_str(), "" | "home");
            if on_home && icon_button(ui, &look, Icon::Settings, 40.0, false, "Settings").clicked() {
                view.page = Page::Settings;
            }
            if icon_button(ui, &look, Icon::Refresh, 40.0, false, "Refresh").clicked() {
                view.send("refreshHome", json!({}));
            }
            if year::season() {
                ui.add_space(6.0);
                if pill(ui, &look, Some(Icon::Insights), "Your year", Some(look.wash(0.3)), look.accent, 34.0).clicked() {
                    view.page = Page::Year;
                }
            }
        });
    });
    ui.add_space(12.0);
    let filter = if home.filter.is_empty() { "ALL" } else { home.filter.as_str() };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (name, label) in FILTERS {
            if chip(ui, &look, label, filter.eq_ignore_ascii_case(name)).clicked() {
                view.send("filter", json!({ "filter": name }));
            }
        }
    });
    // Mood radio, as Home has it in the app: the chip of the radio playing now is the chosen one.
    ui.add_space(8.0);
    let radio = state.queue.radio.as_deref().unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (id, title) in MOODS {
            if chip_with(ui, &look, Some(Icon::Radio), title, radio == format!("{title} radio"), 32.0).clicked() {
                view.send("moodRadio", json!({ "mood": id }));
            }
        }
        if !radio.is_empty() && MOODS.iter().any(|(_, title)| radio == format!("{title} radio")) {
            let doing = if state.playback.status == "resolving" { "Starting" } else { "Playing" };
            ui.label(RichText::new(format!("{doing} {radio}")).font(look::regular(12.0)).color(look.accent));
        }
    });
    ui.add_space(20.0);
    if let Some(error) = &home.error {
        ui.label(RichText::new(error).color(look.error));
        ui.add_space(12.0);
    }
    if !home.pinned.is_empty() {
        track_shelf(ui, view, state, "pinned", "Pinned", Some("Kept here by you"), &home.pinned);
    }
    if !home.recent.is_empty() {
        track_shelf(ui, view, state, "recent", "Jump back in", Some("Where you left off"), &home.recent);
    }
    if home.loading && home.sections.is_empty() {
        ui.add_space(20.0);
        ui.spinner();
        return;
    }
    if home.sections.is_empty() && home.pinned.is_empty() && home.recent.is_empty() {
        empty(ui, &look, "Nothing here yet", "Sign in to a service in Noctorium, or search for something to play.");
    }
    for section in &home.sections {
        if !section.playlists.is_empty() {
            playlist_shelf(ui, view, state, &section.id, &section.title, section.subtitle.as_deref(), &section.playlists);
        } else {
            track_shelf(ui, view, state, &section.id, &section.title, section.subtitle.as_deref(), &section.tracks);
        }
    }
}

fn track_shelf(ui: &mut Ui, view: &mut View, state: &State, id: &str, heading: &str, subtitle: Option<&str>, tracks: &[Track]) {
    let look = view.look;
    section_heading(ui, &look, heading, subtitle);
    // The badge says which service only where a shelf has more than one.
    let mixed = tracks.iter().any(|t| t.provider != tracks[0].provider);
    shelf(ui, ("shelf", id), |ui| {
        for track in tracks {
            let art = view.cover(track.artwork_url.as_deref());
            let response = card(ui, &look, art.as_deref(), &track.title, &track.artist_line, mixed.then_some(track.provider.as_str()), Card { size: 172.0, song: true, round: false });
            if response.clicked() {
                view.play(track, tracks, "home");
            }
            response.context_menu(|ui| widgets::track_menu(ui, view, state, track));
        }
    });
}

fn playlist_shelf(ui: &mut Ui, view: &mut View, state: &State, id: &str, heading: &str, subtitle: Option<&str>, playlists: &[Playlist]) {
    let look = view.look;
    section_heading(ui, &look, heading, subtitle);
    let mixed = playlists.iter().any(|p| p.provider != playlists[0].provider);
    shelf(ui, ("shelf", id), |ui| {
        for playlist in playlists {
            playlist_card(ui, view, state, playlist, mixed);
        }
    });
}

/// A playlist, an album or an artist as a card, which opens it.
fn playlist_card(ui: &mut Ui, view: &mut View, state: &State, playlist: &Playlist, badge: bool) {
    let art = view.cover(playlist.artwork_url.as_deref());
    let kind = Card { size: 172.0, song: false, round: is_artist(playlist) };
    let look = view.look;
    let card = card(ui, &look, art.as_deref(), &playlist.title, &playlist_line(playlist), badge.then_some(playlist.provider.as_str()), kind);
    if card.clicked() {
        view.open_playlist(&playlist.key);
    }
    card.context_menu(|ui| playlists::menu(ui, view, state, playlist));
}

// ----------------------------------------------------------------------------------------------------- Search

/// What a search looks for; people only for somebody who is one of them, with a username.
const KINDS: [(&str, &str); 5] = [("MUSIC", "Music"), ("PLAYLISTS", "Playlists"), ("ARTISTS", "Artists"), ("LYRICS", "Lyrics"), ("USERS", "Users")];

const MODES: [(&str, &str); 9] = [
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

fn search(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let found = &state.search;
    let kind = if found.kind.is_empty() { "MUSIC" } else { found.kind.as_str() };
    ui.add_space(28.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Search").font(look::bold(32.0)).color(look.text));
        ui.add_space(14.0);
        let known = state.raw.get("account").is_some_and(|a| a["username"].is_string());
        for (name, label) in KINDS.into_iter().filter(|(name, _)| known || *name != "USERS") {
            if chip(ui, &look, label, kind == name).clicked() {
                view.send("searchKind", json!({ "kind": name }));
            }
        }
    });
    ui.add_space(18.0);
    let hint = match kind {
        "PLAYLISTS" => "A playlist's name or a mood: “lofi”, “gym”, “90s hits”, or !ytm, !sc for one service",
        "ARTISTS" => "An artist's name, on every service or with !ytm, !sc, !sp, !bc, !am, !dz, !td for one",
        "LYRICS" => "A line of the words; YouTube Music finds the song",
        "USERS" => "Somebody on Noctorium, by @username or name",
        _ => "Artists, songs, albums and playlists, or !ytm, !sc, !sp, !bc, !am, !dz, !td for one service",
    };
    let field = egui::Frame::new().fill(look.card).corner_radius(look::radius(16.0)).inner_margin(egui::Margin::symmetric(14, 10)).stroke(Stroke::new(1.0_f32, look.line)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (glass, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            bars::icon_at(ui, glass, 20.0, Icon::Search, look.subtext);
            ui.add(egui::TextEdit::singleline(&mut view.search).hint_text(hint).frame(false).desired_width(ui.available_width().min(820.0)))
        })
        .inner
    });
    let typed = field.inner;
    if std::mem::take(&mut view.caret_in_search) {
        typed.request_focus();
    }
    if typed.changed() {
        view.send("search", json!({ "query": view.search }));
    }
    if typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && view.search.trim().starts_with("http") {
        view.send("openLink", json!({ "text": view.search.trim(), "action": "PLAY" }));
    }
    ui.add_space(12.0);
    let mode = if found.mode.is_empty() { "HYBRID" } else { found.mode.as_str() };
    if kind == "USERS" {
        let people = state.raw.get("people").cloned().unwrap_or(Value::Null);
        return crate::social::people_found(ui, view, &people);
    }
    // A line of the words is looked for in YouTube Music, whatever service is chosen.
    if kind != "LYRICS" {
        egui::ScrollArea::horizontal().id_salt("modes").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (name, label) in MODES {
                    if chip(ui, &look, label, mode == name).clicked() {
                        view.send("searchMode", json!({ "mode": name }));
                    }
                }
            });
        });
    }
    ui.add_space(18.0);
    // What was searched is Noctorium's: the box takes its words when they come from elsewhere (the phone, the web page).
    if view.search.is_empty() && !found.query.is_empty() {
        view.search = found.query.clone();
    }
    if found.loading {
        ui.add(egui::ProgressBar::new(0.0).animate(true).desired_height(3.0));
    }
    if found.query.trim().is_empty() {
        let name = MODES.iter().find(|(n, _)| *n == mode).map_or("everywhere", |(_, l)| l);
        let line = if mode == "HYBRID" { "YouTube Music, YouTube videos, SoundCloud and Bandcamp results appear together." } else { "What Noctorium finds shows here." };
        ui.add_space(90.0);
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
            bars::icon_at(ui, rect, 44.0, Icon::Sparkle, look.accent);
            ui.add_space(6.0);
            ui.label(RichText::new(format!("Search {name}")).font(look::bold(20.0)).color(look.text));
            ui.label(RichText::new(line).color(look.subtext));
        });
        return;
    }
    let mut shelf_lists: Vec<&Playlist> = Vec::new();
    for p in &found.playlists {
        if !shelf_lists.iter().any(|q| q.key == p.key) {
            shelf_lists.push(p);
        }
    }
    let services = |lists: &[&Playlist]| {
        let mut names: Vec<&str> = Vec::new();
        for p in lists {
            let n = marks::name(&p.provider);
            if !names.contains(&n) {
                names.push(n);
            }
        }
        services_line(&names)
    };
    if kind == "PLAYLISTS" || kind == "ARTISTS" {
        if shelf_lists.is_empty() && !found.loading {
            ui.label(RichText::new(if kind == "ARTISTS" { "No artists by that name." } else { "No playlists by that name." }).color(look.subtext));
        } else {
            ui.label(RichText::new(format!("From {}", services(&shelf_lists))).font(look::regular(12.0)).color(look.subtext));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(16.0, 20.0);
                for p in &shelf_lists {
                    playlist_card(ui, view, state, p, true);
                }
            });
        }
        return;
    }
    if !shelf_lists.is_empty() {
        let heading = if found.tracks.is_empty() { "Playlists" } else { "Albums and artists" };
        section_heading(ui, &look, heading, Some(&format!("From {}", services(&shelf_lists))));
        shelf(ui, "search-shelf", |ui| {
            for p in &shelf_lists {
                playlist_card(ui, view, state, p, true);
            }
        });
    }
    if found.tracks.is_empty() {
        if !found.loading {
            ui.label(RichText::new("Nothing found.").color(look.subtext));
        }
        return;
    }
    // By service, as the Hybrid search's answer is: each service's songs under its name.
    let mut providers: Vec<&str> = Vec::new();
    for t in &found.tracks {
        if !providers.contains(&t.provider.as_str()) {
            providers.push(&t.provider);
        }
    }
    for provider in providers {
        let songs: Vec<Track> = found.tracks.iter().filter(|t| t.provider == provider).cloned().collect();
        ui.horizontal(|ui| {
            widgets::badge(ui, &look, provider, 18.0);
            ui.label(RichText::new(format!("Songs on {}", marks::name(provider))).font(look::bold(19.0)).color(look.text));
        });
        ui.add_space(7.0);
        for track in &songs {
            if track_row(ui, view, state, track, None) {
                view.play(track, &found.tracks, "search");
            }
            ui.add_space(7.0);
        }
        ui.add_space(14.0);
    }
}

// ------------------------------------------------------------------------------------------------- Paste link

/// The box a link goes in, with a button that pastes into it. True once a link is pasted, or Enter pressed on one.
fn link_box(ui: &mut Ui, view: &mut View, hint: &str) -> bool {
    let look = view.look;
    ui.horizontal(|ui| {
        let width = ui.available_width() - 120.0;
        let field = egui::Frame::new().corner_radius(look::radius(14.0)).inner_margin(egui::Margin::symmetric(14, 12)).stroke(Stroke::new(1.0_f32, look.ink(0.24))).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                bars::icon_at(ui, rect, 20.0, Icon::Link, look.subtext);
                ui.add_sized(vec2(width - 62.0, 22.0), egui::TextEdit::singleline(&mut view.link).hint_text(hint).frame(false))
            })
            .inner
        });
        let typed = field.inner;
        if pill(ui, &look, None, "Paste", Some(look.wash(0.3)), look.text, 44.0).clicked() {
            view.link.clear();
            typed.request_focus();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        }
        let pasted = typed.changed() && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
        let entered = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        (pasted || entered) && view.link.trim().starts_with("http")
    })
    .inner
}

fn link(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    ui.add_space(28.0);
    page_heading(ui, &look, "Paste a link", "A song, an album or a playlist from YouTube Music, YouTube, SoundCloud, Bandcamp, Spotify, Apple Music, Deezer or Tidal. It plays as soon as it is pasted.");
    ui.add_space(16.0);
    if link_box(ui, view, "https://music.youtube.com/watch?v=…") {
        view.send("openLink", json!({ "text": view.link.trim(), "action": "PLAY" }));
    }
    let text = view.link.trim().to_string();
    if !text.is_empty() {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            for (label, action, first) in [("Play", "PLAY", true), ("Add to queue", "QUEUE", false), ("Download", "DOWNLOAD", false), ("Save to Library", "SAVE", false)] {
                let pressed = if first { primary(ui, &look, label) } else { secondary(ui, &look, label) };
                if pressed.clicked() {
                    view.send("openLink", json!({ "text": text, "action": action }));
                }
            }
        });
    }
    link_status(ui, view, state);
}

/// What came of the link pasted last.
fn link_status(ui: &mut Ui, view: &View, state: &State) {
    let look = view.look;
    if let Some(link) = state.raw.get("link") {
        ui.add_space(16.0);
        let status = link["status"].as_str().unwrap_or("idle");
        match status {
            "opening" => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Opening…");
                });
            }
            "done" | "failed" => {
                let message = link["message"].as_str().map(str::to_string).unwrap_or_else(|| format!("{} songs", link["trackCount"].as_u64().unwrap_or(0)));
                ui.label(RichText::new(message).color(if status == "failed" { look.error } else { look.subtext }));
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------------- Library

fn library(ui: &mut Ui, view: &mut View, state: &State) {
    let lib = &state.library;
    if let (Some(artist), Some(open)) = (&lib.artist, &lib.open) {
        return artist_page(ui, view, state, artist, open);
    }
    if let Some(local) = &lib.open_local {
        return local_page(ui, view, state, local);
    }
    if let Some(open) = &lib.open {
        return playlist_page(ui, view, state, open);
    }
    if lib.open_loading {
        if back(ui, &view.look) {
            view.send("closePlaylist", json!({}));
        }
        ui.add_space(30.0);
        ui.spinner();
        return;
    }
    let look = view.look;
    ui.add_space(28.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, &look, Icon::Refresh, 40.0, false, "Refresh").clicked() {
                view.send("refreshLibrary", json!({ "force": true }));
            }
            if pill(ui, &look, Some(Icon::Link), "Paste link", None, look.accent, 40.0).clicked() {
                view.page = Page::Link;
            }
            if pill(ui, &look, Some(Icon::Plus), "New playlist", Some(look.accent), look.on_accent, 40.0).clicked() {
                view.dialog = Some(Dialog::Name { heading: "New playlist".into(), hint: "Kept in Noctorium on this computer.".into(), yes: "Make it", text: String::new(), command: "createPlaylist", fields: json!({}) });
            }
            if pill(ui, &look, Some(Icon::Tune), "Smart playlist", None, look.accent, 40.0).clicked() {
                view.dialog = Some(Dialog::Smart { of: None, name: String::new(), rules: playlists::full(&Value::Null) });
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                page_heading(ui, &look, "Your library", "Playlists you made or imported here, and playlists from your accounts and the links you follow.");
            });
        });
    });
    ui.add_space(14.0);
    if let Some(error) = &lib.error {
        ui.label(RichText::new(error).color(look.error));
    }
    if let Some(error) = &lib.open_error {
        ui.label(RichText::new(error).color(look.error));
    }
    // Liked songs first, a card each, as `LikedCard`.
    let liked: Vec<&Playlist> = lib.playlists.iter().filter(|p| p.liked).collect();
    if !liked.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
            for p in liked {
                if liked_card(ui, &look, p).clicked() {
                    view.open_playlist(&p.key);
                }
            }
        });
        ui.add_space(20.0);
    }
    if !lib.local.is_empty() {
        for local in &lib.local {
            let first = local.tracks.first();
            let art = view.cover(first.and_then(|t| t.artwork_url.as_deref()));
            let line = if local.smart.is_some() { "Smart playlist • chosen each time it is opened".into() } else { format!("{} • made in Noctorium", tracks_line(local.tracks.len())) };
            let row = list_row(ui, view, state, art, &local.title, &line, None, &format!("local:{}", local.id));
            if row.clicked() {
                view.open_local(&local.id);
            }
            row.context_menu(|ui| playlists::local_menu(ui, view, state, local));
        }
        ui.add_space(20.0);
    }
    let others: Vec<&Playlist> = lib.playlists.iter().filter(|p| !p.liked).collect();
    if !others.is_empty() {
        ui.label(RichText::new("From your accounts and links").font(look::semibold(12.0)).color(look.subtext));
        ui.add_space(6.0);
        for p in others {
            let art = view.cover(p.artwork_url.as_deref());
            let row = list_row(ui, view, state, art, &p.title, &playlist_line(p), Some(&p.provider), &p.key);
            if row.clicked() {
                view.open_playlist(&p.key);
            }
            row.context_menu(|ui| playlists::menu(ui, view, state, p));
        }
    }
    if lib.playlists.is_empty() && lib.local.is_empty() {
        if lib.loading {
            ui.spinner();
        } else {
            empty(ui, &look, "No playlists yet", "Sign in to YouTube Music or SoundCloud in Noctorium, and their playlists show here.");
        }
    }
}

/// A service's liked songs, as `LikedCard`: the heart on the accent's wash.
fn liked_card(ui: &mut Ui, look: &Look, playlist: &Playlist) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(260.0, 92.0), Sense::click());
    let fill = if response.hovered() { look.wash(0.42) } else { look.wash(0.3) };
    ui.painter().rect_filled(rect, corner(16.0), fill);
    let heart = egui::Rect::from_min_size(rect.min + vec2(18.0, 24.0), vec2(44.0, 44.0));
    crate::icons::paint(ui.painter(), heart, Icon::HeartFilled, look.accent);
    ui.painter().text(rect.min + vec2(76.0, 30.0), egui::Align2::LEFT_CENTER, &playlist.title, look::bold(16.0), look.text);
    let line = format!("{} · {}", marks::name(&playlist.provider), playlist.track_count.map_or("Liked songs".into(), |n| format!("{n} songs")));
    ui.painter().text(rect.min + vec2(76.0, 56.0), egui::Align2::LEFT_CENTER, line, look::regular(12.0), look.subtext);
    crate::app::labelled(&response, &playlist.title);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A playlist in the Library's list, as `PlaylistRow`, with its pin.
#[allow(clippy::too_many_arguments)]
fn list_row(ui: &mut Ui, view: &mut View, state: &State, art: Option<String>, name: &str, line: &str, provider: Option<&str>, key: &str) -> egui::Response {
    let look = view.look;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        ui.add_space(7.0);
        return response;
    }
    ui.painter().rect_filled(rect, corner(14.0), if response.hovered() { look.raised } else { look.card.gamma_multiply(0.7) });
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(10.0, 6.0))).layout(Layout::left_to_right(Align::Center)));
    cover(&mut child, &look, art.as_deref(), 52.0, 8.0);
    child.add_space(12.0);
    child.vertical(|ui| {
        ui.add_space(8.0);
        ui.label(RichText::new(name).font(look::bold(14.0)).color(look.text));
        ui.label(RichText::new(line).font(look::regular(12.0)).color(look.subtext));
    });
    child.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let (arrow, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        bars::icon_at(ui, arrow, 20.0, Icon::ChevronRight, look.subtext);
        let pinned = state.library.pinned.iter().any(|k| k == key);
        if icon_button(ui, &look, Icon::Pin, 32.0, pinned, if pinned { "Unpin" } else { "Pin to the top" }).clicked() {
            view.send("togglePin", json!({ "key": key }));
        }
        match provider {
            Some(p) => widgets::badge(ui, &look, p, 16.0),
            None => widgets::noctorium_badge(ui, 16.0),
        }
    });
    crate::app::labelled(&response, name);
    ui.add_space(7.0);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// "1 track", "12 tracks".
fn tracks_line(count: usize) -> String {
    format!("{count} {}", if count == 1 { "track" } else { "tracks" })
}

/// The head of a playlist's page: its cover, name, line, Play and Shuffle, and what else `more` can do to it.
#[allow(clippy::too_many_arguments)]
fn detail_head(ui: &mut Ui, view: &mut View, art: Option<String>, kind: &str, name: &str, line: &str, round: bool, more: impl FnOnce(&mut Ui, &mut View)) -> (bool, bool) {
    let look = view.look;
    let mut pressed = (false, false);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        cover(ui, &look, art.as_deref(), 180.0, if round { 90.0 } else { 16.0 });
        ui.add_space(22.0);
        ui.vertical(|ui| {
            ui.add_space(40.0);
            ui.label(RichText::new(kind).font(look::regular(12.0)).color(look.subtext));
            ui.label(RichText::new(name).font(look::bold(30.0)).color(look.text));
            ui.label(RichText::new(line).color(look.subtext));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                pressed.0 = pill(ui, &look, Some(Icon::Play), "Play", Some(look.accent), look.on_accent, 40.0).clicked();
                pressed.1 = pill(ui, &look, Some(Icon::Shuffle), "Shuffle", None, look.text, 40.0).clicked();
                let button = icon_button(ui, &look, Icon::More, 40.0, false, "More");
                egui::Popup::menu(&button).show(|ui| more(ui, view));
            });
        });
    });
    ui.add_space(20.0);
    pressed
}

fn playlist_page(ui: &mut Ui, view: &mut View, state: &State, open: &Playlist) {
    let look = view.look;
    if back(ui, &look) {
        view.send("closePlaylist", json!({}));
        return;
    }
    let tracks: &[Track] = open.tracks.as_deref().unwrap_or(&[]);
    let kind = if open.liked { "Liked songs".to_string() } else { format!("Playlist · {}", marks::name(&open.provider)) };
    let line = [open.owner_name.clone(), Some(format!("{} songs", open.track_count.unwrap_or(tracks.len() as u32)))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let art = view.cover(open.artwork_url.as_deref().or(tracks.first().and_then(|t| t.artwork_url.as_deref())));
    let (play, shuffle) = detail_head(ui, view, art, &kind, &open.title, &line, false, |ui, view| playlists::menu(ui, view, state, open));
    if play || shuffle {
        view.send("playPlaylist", json!({ "key": open.key, "shuffle": shuffle }));
    }
    if state.library.open_loading && tracks.is_empty() {
        ui.spinner();
    }
    let within = open.editable.then(|| json!({ "key": open.key }));
    if let Some(track) = playlists::songs(ui, view, state, tracks, within) {
        view.send("playPlaylist", json!({ "key": open.key, "startAt": track.key }));
    }
}

fn local_page(ui: &mut Ui, view: &mut View, state: &State, local: &LocalPlaylist) {
    let look = view.look;
    if back(ui, &look) {
        view.send("closeLocal", json!({}));
        return;
    }
    let art = view.cover(local.artwork_url.as_deref().or(local.tracks.first().and_then(|t| t.artwork_url.as_deref())));
    let (play, shuffle) = detail_head(ui, view, art, if local.smart.is_some() { "Smart playlist" } else { "Noctorium playlist" }, &local.title, &format!("{} songs", local.tracks.len()), false, |ui, view| playlists::local_menu(ui, view, state, local));
    if play || shuffle {
        view.send("playLocal", json!({ "id": local.id, "shuffle": shuffle }));
    }
    if local.tracks.is_empty() {
        let line = if local.smart.is_some() { "No songs match its rules yet." } else { "No songs yet: add some from any song's menu." };
        ui.label(RichText::new(line).color(look.subtext));
    }
    let within = local.smart.is_none().then(|| json!({ "localId": local.id }));
    if let Some(track) = playlists::songs(ui, view, state, &local.tracks, within) {
        view.send("playLocal", json!({ "id": local.id, "startAt": track.key }));
    }
}

/// An artist's page, as `ArtistDetail`: their picture, name, service and followers, what they say about themselves,
/// Play and Shuffle, their songs numbered, then their albums and the rest in rows.
fn artist_page(ui: &mut Ui, view: &mut View, state: &State, artist: &noctorium_client::parts::ArtistPage, open: &Playlist) {
    let look = view.look;
    if back(ui, &look) {
        view.send("closePlaylist", json!({}));
        return;
    }
    let tracks: &[Track] = open.tracks.as_deref().unwrap_or(&[]);
    let mut line = vec![marks::name(&artist.provider).to_string()];
    if !tracks.is_empty() {
        line.push(format!("{} songs", tracks.len()));
    }
    if let Some(f) = &artist.followers {
        line.push(f.clone());
    }
    let art = view.cover(artist.picture.as_deref().or(tracks.first().and_then(|t| t.artwork_url.as_deref())));
    let (play, shuffle) = detail_head(ui, view, art, "Artist", &artist.name, &line.join(" · "), true, |ui, view| playlists::menu(ui, view, state, open));
    if play || shuffle {
        view.send("playPlaylist", json!({ "key": open.key, "shuffle": shuffle }));
    }
    if let Some(about) = artist.about.as_deref().filter(|a| !a.is_empty()) {
        ui.label(RichText::new(about).color(look.subtext));
        ui.add_space(14.0);
    }
    if let Some(url) = &artist.page_url {
        if ui.link(format!("Their page on {}", marks::name(&artist.provider))).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        ui.add_space(14.0);
    }
    if state.library.open_loading && tracks.is_empty() {
        ui.spinner();
    }
    let shown = if artist.popular > 0 { (artist.popular as usize).min(tracks.len()) } else { tracks.len() };
    if !tracks.is_empty() {
        section_heading(ui, &look, "Songs", None);
    }
    for (i, track) in tracks.iter().take(shown).enumerate() {
        if track_row(ui, view, state, track, Some(i + 1)) {
            view.send("playPlaylist", json!({ "key": open.key, "startAt": track.key }));
        }
        ui.add_space(7.0);
    }
    ui.add_space(14.0);
    for row in &artist.rows {
        playlist_shelf(ui, view, state, &format!("artist-{}", row.title), &row.title, None, &row.playlists);
    }
}

// -------------------------------------------------------------------------------------------------- Downloads

fn downloads(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let d = &state.downloads;
    let bytes: u64 = d.entries.iter().map(|e| e.bytes).sum();
    let kept = if d.entries.is_empty() { "Nothing kept yet".to_string() } else { format!("{} • {:.1} MB on this computer", tracks_line(d.entries.len()), bytes as f64 / 1_048_576.0) };
    ui.add_space(28.0);
    page_heading(ui, &look, "Downloads", &kept);
    ui.add_space(16.0);
    let entered = link_box(ui, view, "Paste a link to download it");
    ui.add_space(10.0);
    let pressed = !view.link.trim().is_empty() && pill(ui, &look, Some(Icon::Download), "Download", Some(look.accent), look.on_accent, 40.0).clicked();
    if entered || pressed {
        view.send("openLink", json!({ "text": view.link.trim(), "action": "DOWNLOAD" }));
        view.link.clear();
    }
    link_status(ui, view, state);
    ui.add_space(18.0);
    if let Some(message) = &d.message {
        ui.label(RichText::new(message).color(look.subtext));
        ui.add_space(10.0);
    }
    if !d.active.is_empty() {
        section_heading(ui, &look, "Downloading", None);
        for job in &d.active {
            ui.horizontal(|ui| {
                cover(ui, &look, view.cover(job.track.artwork_url.as_deref()).as_deref(), 40.0, 7.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&job.track.title).font(look::bold(13.0)).color(look.text));
                    let failed = job.stage.eq_ignore_ascii_case("failed");
                    let line = job.detail.clone().unwrap_or_else(|| if failed { "Failed".into() } else { format!("{:.0}%", job.progress * 100.0) });
                    ui.label(RichText::new(line).font(look::regular(12.0)).color(if failed { look.error } else { look.subtext }));
                    ui.add(egui::ProgressBar::new(job.progress).desired_width(320.0).desired_height(4.0).fill(look.accent));
                });
                if ui.button("Cancel").clicked() {
                    view.send("cancelDownload", json!({ "key": job.track.key }));
                }
            });
            ui.add_space(10.0);
        }
        ui.add_space(10.0);
    }
    if d.entries.is_empty() {
        if d.active.is_empty() {
            ui.label(RichText::new("ON THIS COMPUTER").font(look::bold(10.0)).extra_letter_spacing(1.0).color(look.subtext.gamma_multiply(0.6)));
            ui.add_space(8.0);
            ui.label(RichText::new("Nothing yet. Download a song with the arrow beside it anywhere in Noctorium, or paste its link above.").color(look.subtext));
        }
        return;
    }
    ui.horizontal(|ui| {
        if pill(ui, &look, Some(Icon::Play), "Play all", Some(look.accent), look.on_accent, 40.0).clicked() {
            view.send("playDownloads", json!({}));
        }
        // Asked twice: there is no undoing it.
        let (id, now) = (egui::Id::new("delete-all"), ui.input(|i| i.time));
        let sure = ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|at| now - at < 6.0);
        if pill(ui, &look, Some(Icon::Delete), if sure { "Press again to delete them all" } else { "Delete all" }, None, if sure { look.error } else { look.text }, 40.0).clicked() {
            if sure {
                view.send("deleteAllDownloads", json!({}));
                ui.data_mut(|d| d.remove::<f64>(id));
            } else {
                ui.data_mut(|d| d.insert_temp(id, now));
            }
        }
    });
    ui.add_space(14.0);
    for (i, entry) in d.entries.iter().enumerate() {
        let track = &entry.track;
        if track_row(ui, view, state, track, Some(i + 1)) {
            view.send("playDownloads", json!({ "startAt": track.key }));
        }
        ui.horizontal(|ui| {
            ui.add_space(52.0);
            ui.label(RichText::new(format!("{:.1} MB", entry.bytes as f64 / 1_048_576.0)).font(look::regular(11.0)).color(look.subtext));
            if ui.small_button("Delete").clicked() {
                view.send("deleteDownload", json!({ "key": track.key }));
            }
        });
        ui.add_space(7.0);
    }
}

// ------------------------------------------------------------------------------------------------------ Queue

/// The queue, as `QueueScreen`: its length, the actions, then every song, the one playing lit. Dragged by the handle a
/// song moves; ✕ takes it out; a click jumps there. Autoplay's suggestions after.
fn queue(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let queue = &state.queue;
    ui.add_space(28.0);
    let count = tracks_line(queue.tracks.len());
    let line = if queue.current_index >= 0 { format!("{count} • {} playing", queue.current_index + 1) } else { count };
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let more = icon_button(ui, &look, Icon::More, 40.0, false, "More");
            egui::Popup::menu(&more).show(|ui| {
                for (label, kind) in [("Shuffle what comes after", "shuffleUpcoming"), ("Clear what comes after", "clearUpcoming")] {
                    item(ui, label, || view.send(kind, json!({})));
                }
                item(ui, "Save as a playlist…", || {
                    let hint = "Every song once, in the queue's order.".into();
                    view.dialog = Some(Dialog::Name { heading: "Save the queue".into(), hint, yes: "Save", text: String::new(), command: "saveQueue", fields: json!({}) });
                });
            });
            for (label, kind, colour) in [("Clear", "clearQueue", look.accent), ("Clear all but this song", "clearAllButCurrent", look.subtext)] {
                if ui.add(egui::Button::new(RichText::new(label).font(look::semibold(13.0)).color(colour)).frame(false)).clicked() {
                    view.send(kind, json!({}));
                }
                ui.add_space(8.0);
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| page_heading(ui, &look, "Queue", &line));
        });
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let is = |part: &str, key: &str| state.raw.get(part).and_then(|p| p[key].as_bool()).unwrap_or(false);
        if chip_with(ui, &look, Some(Icon::Shuffle), "Shuffle", queue.shuffle, 34.0).clicked() {
            view.send("shuffle", json!({}));
        }
        let one = queue.repeat.eq_ignore_ascii_case("one");
        let all = queue.repeat.eq_ignore_ascii_case("all");
        let label = if one { "Repeating this song" } else if all { "Repeating all" } else { "Repeat" };
        if chip_with(ui, &look, Some(if one { Icon::RepeatOne } else { Icon::Repeat }), label, one || all, 34.0).clicked() {
            view.send("repeat", json!({}));
        }
        let autoplay = is("settings", "autoplay");
        if chip_with(ui, &look, Some(Icon::Infinity), if autoplay { "Autoplay on" } else { "Autoplay off" }, autoplay, 34.0).clicked() {
            view.send("autoplay", json!({ "on": !autoplay }));
        }
        let stops = is("playback", "stopAfterCurrent");
        if chip_with(ui, &look, Some(Icon::Stop), "Stop after this song", stops, 34.0).clicked() {
            view.send("stopAfterCurrent", json!({ "on": !stops }));
        }
    });
    ui.add_space(14.0);
    if queue.tracks.is_empty() {
        empty(ui, &look, "The queue is empty", "Play something, or add songs from their menus.");
        return;
    }
    let current = usize::try_from(queue.current_index).ok();
    let mut moved: Option<(usize, usize)> = None;
    egui::ScrollArea::vertical().id_salt("queue").auto_shrink([false, false]).show(ui, |ui| {
        widgets::rows(ui, queue.tracks.len(), 62.0, |ui, index| {
            let track = &queue.tracks[index];
            let playing = current == Some(index);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
            let fill = if playing { look.wash(0.2) } else if response.hovered() { look.raised } else { look.card.gamma_multiply(0.55) };
            ui.painter().rect_filled(rect, corner(12.0), fill);
            // A song dragged over this one would land here.
            if let Some(from) = response.dnd_hover_payload::<usize>() {
                let y = if *from < index { rect.bottom() } else { rect.top() };
                ui.painter().hline(rect.x_range(), y, Stroke::new(2.0_f32, look.accent));
            }
            if let Some(from) = response.dnd_release_payload::<usize>() {
                moved = Some((*from, index));
            }
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(10.0, 6.0))).layout(Layout::left_to_right(Align::Center)));
            let handle = child.dnd_drag_source(egui::Id::new(("queue-row", index)), index, |ui| {
                // Six dots, the handle Material draws.
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 24.0), Sense::hover());
                for (x, y) in [(5.0, 6.0), (11.0, 6.0), (5.0, 12.0), (11.0, 12.0), (5.0, 18.0), (11.0, 18.0)] {
                    ui.painter().circle_filled(rect.min + vec2(x, y), 1.8, look.subtext);
                }
            });
            handle.response.on_hover_cursor(egui::CursorIcon::Grab);
            let (place, _) = child.allocate_exact_size(vec2(28.0, 40.0), Sense::hover());
            if playing {
                bars::icon_at(&child, place, 18.0, Icon::NowPlaying, look.accent);
            } else {
                child.painter().text(place.center(), egui::Align2::CENTER_CENTER, index + 1, look::regular(12.0), look.subtext);
            }
            cover(&mut child, &look, view.cover(track.artwork_url.as_deref()).as_deref(), 40.0, 7.0);
            child.add_space(10.0);
            child.allocate_ui(vec2((child.available_width() - 190.0).max(60.0), 40.0), |ui| {
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(&track.title).font(look::bold(13.0)).color(if playing { look.accent } else { look.text })).truncate().selectable(false));
                    ui.add(egui::Label::new(RichText::new(&track.artist_line).font(look::regular(11.0)).color(look.subtext)).truncate().selectable(false));
                });
            });
            child.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, &look, Icon::Close, 30.0, false, "Remove from the queue").clicked() {
                    view.send("removeQueue", json!({ "index": index }));
                }
                if index + 1 < queue.tracks.len() && icon_button(ui, &look, Icon::ChevronDown, 30.0, false, "Move down").clicked() {
                    moved = Some((index, index + 1));
                }
                if index > 0 && icon_button(ui, &look, Icon::ChevronUp, 30.0, false, "Move up").clicked() {
                    moved = Some((index, index - 1));
                }
                if let Some(ms) = track.duration_ms {
                    ui.label(RichText::new(clock(ms)).font(look::regular(12.0)).color(look.subtext));
                }
                widgets::badge(ui, &look, &track.provider, 16.0);
            });
            crate::app::labelled(&response, &track.title);
            if response.clicked() {
                view.send("jump", json!({ "index": index }));
            }
            response.context_menu(|ui| widgets::track_menu(ui, view, state, track));
        });
        if !queue.suggestions.is_empty() {
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                let (mark, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                bars::icon_at(ui, mark, 16.0, Icon::Infinity, look.subtext);
                let from = queue.suggestions_from.as_ref().map_or("Autoplay".into(), |f| format!("Autoplay · {f}"));
                ui.label(RichText::new(from).font(look::semibold(13.0)).color(look.subtext));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, &look, Icon::Refresh, 30.0, false, "Other songs").clicked() {
                        view.send("refreshSuggestions", json!({}));
                    }
                });
            });
            ui.add_space(6.0);
            for (i, track) in queue.suggestions.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    let row = ui.allocate_ui(vec2((ui.available_width() - 136.0).max(100.0), 52.0), |ui| small_row(ui, view, track)).inner;
                    row.context_menu(|ui| widgets::track_menu(ui, view, state, track));
                    widgets::badge(ui, &look, &track.provider, 16.0);
                    // Only the first is a suggestion Noctorium takes orders for; the others are songs picked here.
                    if icon_button(ui, &look, Icon::Play, 30.0, false, "Play now").clicked() || row.clicked() {
                        if i == 0 {
                            view.send("playSuggestion", json!({}));
                        } else {
                            view.play(track, std::slice::from_ref(track), "queue");
                        }
                    }
                    if icon_button(ui, &look, Icon::Plus, 30.0, false, "Add to the queue").clicked() {
                        if i == 0 {
                            view.send("keepSuggestion", json!({}));
                        } else {
                            view.with_track("addToQueue", track);
                        }
                    }
                    if i == 0 && icon_button(ui, &look, Icon::Close, 30.0, false, "Not this one").clicked() {
                        view.send("removeSuggestion", json!({}));
                    }
                });
            }
        }
    });
    if let Some((from, to)) = moved.filter(|(f, t)| f != t) {
        view.send("moveQueue", json!({ "from": from, "to": to }));
    }
}

// ---------------------------------------------------------------------------------------------------- Connect

/// Noctorium Connect, as `ConnectTab`: this device, the others it can play on, and who is in control.
fn connect(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let c = &state.connect;
    title(ui, &look, "Connect");
    ui.label(RichText::new("Play on your other devices with Noctorium, or let them play here.").color(look.subtext));
    ui.add_space(14.0);
    let mut on = c.enabled;
    if ui.checkbox(&mut on, "Noctorium Connect").changed() {
        view.send("connect", json!({ "on": on }));
    }
    if !c.available {
        ui.label(RichText::new("Connect is not available on this computer.").color(look.subtext));
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("This device:").color(look.subtext));
        ui.label(RichText::new(&c.this_device).font(look::bold(14.0)).color(look.text));
    });
    if let Some(by) = &c.controlled_by {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{by} is playing here.")).color(look.accent));
            if ui.button("Stop them").clicked() {
                view.send("stopControlling", json!({}));
            }
        });
    }
    if let Some(target) = &c.target {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Playing on {}", target.name)).color(look.accent));
            if primary(ui, &look, "Bring it back here").clicked() {
                view.send("bringBack", json!({}));
            }
        });
    }
    ui.add_space(20.0);
    section_heading(ui, &look, "Devices", None);
    if c.busy {
        ui.spinner();
    }
    if c.devices.is_empty() {
        ui.label(RichText::new(if c.enabled { "Looking for devices…" } else { "Turn Connect on to see your devices." }).color(look.subtext));
    }
    for device in &c.devices {
        let chosen = c.target.as_ref().is_some_and(|t| t.id == device.id);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().min(560.0), 56.0), Sense::click());
        ui.painter().rect_filled(rect, corner(12.0), if chosen { look.wash(0.25) } else if response.hovered() { look.raised } else { look.card });
        bars::icon_at(ui, egui::Rect::from_center_size(rect.left_center() + vec2(26.0, 0.0), vec2(24.0, 24.0)), 22.0, bars::device_icon(&device.kind), look.text);
        crate::app::labelled(&response, &device.name);
        ui.painter().text(rect.left_center() + vec2(52.0, 0.0), egui::Align2::LEFT_CENTER, &device.name, look::bold(14.0), look.text);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !chosen {
            view.send("playOn", json!({ "id": device.id }));
        }
        ui.add_space(8.0);
    }
}

// --------------------------------------------------------------------------------------------------- Settings

/// One of the theme's swatches: its page and accent, and its name.
pub fn swatch(ui: &mut Ui, look: &Look, theme: &Value, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(112.0, 72.0), Sense::click());
    let field = |k: &str| crate::look::hex(theme[k].as_str().unwrap_or_default(), look.card);
    ui.painter().rect(rect, 12.0, field("background"), Stroke::new(if selected { 2.0_f32 } else { 1.0 }, if selected { look.accent } else { look.line }), egui::StrokeKind::Inside);
    ui.painter().circle_filled(rect.left_top() + vec2(22.0, 22.0), 9.0, field("accent"));
    ui.painter().rect_filled(egui::Rect::from_min_size(rect.left_top() + vec2(40.0, 16.0), vec2(56.0, 12.0)), 4.0, field("card"));
    ui.painter().with_clip_rect(rect.shrink(4.0)).text(rect.left_bottom() + vec2(12.0, -16.0), egui::Align2::LEFT_CENTER, theme["title"].as_str().unwrap_or_default(), look::regular(12.0), field("text"));
    crate::app::labelled(&response, theme["title"].as_str().unwrap_or_default());
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// `ARTWORK` → `Artwork`, for a name the wire gives no title.
pub fn title_case(name: &str) -> String {
    let lower = name.replace('_', " ").to_lowercase();
    let mut chars = lower.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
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
}
