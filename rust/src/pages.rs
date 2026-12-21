//! The pages, each after its Kotlin desktop counterpart (`NoctoriumApp.kt`, `NowPlayingLayouts.kt`,
//! `PlaybackQueueUi.kt`, `ConnectTab.kt`, `Downloads.kt`), drawn from Noctorium's state alone.

use crate::app::{icon_button, play_button, Page, View};
use crate::icons::Icon;
use crate::look::{self, Look};
use crate::widgets::{self, back, card, chip, cover, empty, playlist_line, primary, secondary, section_heading, shelf, title, track_row};
use crate::{clock, marks, track_json};
use eframe::egui::{self, vec2, Align, Layout, RichText, Sense, Stroke, Ui};
use noctorium_client::parts::{LocalPlaylist, Playlist, Track};
use noctorium_client::State;
use serde_json::{json, Value};

pub fn show(ui: &mut Ui, view: &mut View, state: &State) {
    match view.page {
        Page::NowPlaying => now_playing(ui, view, state),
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
                    _ => settings(ui, view, state),
                }
                ui.add_space(36.0);
            });
        }
    }
}

// ------------------------------------------------------------------------------------------------------- Home

const FILTERS: [(&str, &str); 9] = [
    ("ALL", "All"),
    ("YOUTUBE_MUSIC", "YouTube Music"),
    ("SOUNDCLOUD", "SoundCloud"),
    ("BANDCAMP", "Bandcamp"),
    ("SPOTIFY", "Spotify"),
    ("VK", "VK Music"),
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
            if widgets::icon_button_text(ui, &look, "⟳", 36.0, "Refresh").clicked() {
                view.send("refreshHome", json!({}));
            }
            let on_home = state.raw.get("settings").and_then(|s| s["settingsButton"].as_str()).unwrap_or("home") == "home";
            if on_home && widgets::icon_button_text(ui, &look, "⚙", 36.0, "Settings").clicked() {
                view.page = Page::Settings;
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
            if chip(ui, &look, title, radio == format!("{title} radio")).clicked() {
                view.send("moodRadio", json!({ "mood": id }));
            }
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
            playlist_shelf(ui, view, &section.id, &section.title, section.subtitle.as_deref(), &section.playlists);
        } else {
            track_shelf(ui, view, state, &section.id, &section.title, section.subtitle.as_deref(), &section.tracks);
        }
    }
}

fn track_shelf(ui: &mut Ui, view: &mut View, state: &State, id: &str, heading: &str, subtitle: Option<&str>, tracks: &[Track]) {
    let look = view.look;
    section_heading(ui, &look, heading, subtitle);
    shelf(ui, ("shelf", id), |ui| {
        for track in tracks {
            let art = view.cover(track.artwork_url.as_deref());
            let response = card(ui, &look, art.as_deref(), &track.title, &track.artist_line, Some(&track.provider), 156.0);
            if response.clicked() {
                view.play(track, tracks, "home");
            }
            response.context_menu(|ui| widgets::track_menu(ui, view, state, track));
        }
    });
}

fn playlist_shelf(ui: &mut Ui, view: &mut View, id: &str, heading: &str, subtitle: Option<&str>, playlists: &[Playlist]) {
    let look = view.look;
    section_heading(ui, &look, heading, subtitle);
    shelf(ui, ("shelf", id), |ui| {
        for playlist in playlists {
            let art = view.cover(playlist.artwork_url.as_deref());
            if card(ui, &look, art.as_deref(), &playlist.title, &playlist_line(playlist), Some(&playlist.provider), 156.0).clicked() {
                view.open_playlist(&playlist.key);
            }
        }
    });
}

// ----------------------------------------------------------------------------------------------------- Search

const KINDS: [(&str, &str); 3] = [("MUSIC", "Music"), ("PLAYLISTS", "Playlists"), ("ARTISTS", "Artists")];

const MODES: [(&str, &str); 10] = [
    ("HYBRID", "Hybrid"),
    ("SOUNDCLOUD", "SoundCloud"),
    ("YOUTUBE_MUSIC", "YouTube Music"),
    ("YOUTUBE_VIDEO", "YouTube Videos"),
    ("BANDCAMP", "Bandcamp"),
    ("SPOTIFY", "Spotify"),
    ("VK", "VK Music"),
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
        for (name, label) in KINDS {
            if chip(ui, &look, label, kind == name).clicked() {
                view.send("searchKind", json!({ "kind": name }));
            }
        }
    });
    ui.add_space(18.0);
    let hint = match kind {
        "PLAYLISTS" => "A playlist's name or a mood: “lofi”, “gym”, “90s hits”, or !ytm, !sc for one service",
        "ARTISTS" => "An artist's name, on every service or with !ytm, !sc, !sp, !bc, !vk, !am, !dz, !td for one",
        _ => "Artists, songs, albums and playlists, or !ytm, !sc, !sp, !bc, !vk, !am, !dz, !td for one service",
    };
    let field = egui::Frame::new().fill(look.card).corner_radius(16).inner_margin(egui::Margin::symmetric(14, 10)).stroke(Stroke::new(1.0_f32, look.line)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("🔍").color(look.subtext));
            ui.add(egui::TextEdit::singleline(&mut view.search).hint_text(hint).frame(false).desired_width(ui.available_width().min(820.0)))
        })
        .inner
    });
    let typed = field.inner;
    if typed.changed() {
        view.send("search", json!({ "query": view.search }));
    }
    if typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && view.search.trim().starts_with("http") {
        view.send("openLink", json!({ "text": view.search.trim(), "action": "PLAY" }));
    }
    ui.add_space(12.0);
    let mode = if found.mode.is_empty() { "HYBRID" } else { found.mode.as_str() };
    egui::ScrollArea::horizontal().id_salt("modes").show(ui, |ui| {
        ui.horizontal(|ui| {
            for (name, label) in MODES {
                if chip(ui, &look, label, mode == name).clicked() {
                    view.send("searchMode", json!({ "mode": name }));
                }
            }
        });
    });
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
        empty(ui, &look, &format!("Search {name}"), "Type above: Noctorium searches, and what it finds shows here.");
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
            ui.label(RichText::new(format!("From {}", services(&shelf_lists))).size(12.0).color(look.subtext));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(16.0, 20.0);
                for p in &shelf_lists {
                    let art = view.cover(p.artwork_url.as_deref());
                    if card(ui, &look, art.as_deref(), &p.title, &playlist_line(p), Some(&p.provider), 156.0).clicked() {
                        view.open_playlist(&p.key);
                    }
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
                let art = view.cover(p.artwork_url.as_deref());
                if card(ui, &look, art.as_deref(), &p.title, &playlist_line(p), Some(&p.provider), 156.0).clicked() {
                    view.open_playlist(&p.key);
                }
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

fn link(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    title(ui, &look, "Paste link");
    ui.label(RichText::new("A song, a playlist or an album from YouTube, SoundCloud, Spotify, Bandcamp and the rest: Noctorium opens it.").color(look.subtext));
    ui.add_space(14.0);
    egui::Frame::new().fill(look.card).corner_radius(16).inner_margin(egui::Margin::symmetric(14, 10)).stroke(Stroke::new(1.0_f32, look.line)).show(ui, |ui| {
        ui.add(egui::TextEdit::singleline(&mut view.link).hint_text("https://…").frame(false).desired_width(ui.available_width().min(820.0)));
    });
    ui.add_space(12.0);
    let text = view.link.trim().to_string();
    ui.horizontal(|ui| {
        for (label, action, first) in [("Play", "PLAY", true), ("Add to queue", "QUEUE", false), ("Download", "DOWNLOAD", false), ("Save to Library", "SAVE", false)] {
            let pressed = if first { primary(ui, &look, label) } else { secondary(ui, &look, label) };
            if pressed.clicked() && !text.is_empty() {
                view.send("openLink", json!({ "text": text, "action": action }));
            }
        }
    });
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
        ui.label(RichText::new("Library").font(look::bold(32.0)).color(look.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button_text(ui, &look, "⟳", 36.0, "Refresh").clicked() {
                view.send("refreshLibrary", json!({ "force": true }));
            }
            if secondary(ui, &look, "+  New playlist").clicked() && view.new_playlist.is_none() {
                view.new_playlist = Some(String::new());
            }
        });
    });
    ui.add_space(14.0);
    // A Noctorium playlist's name, as `NewPlaylistDialog` asks for it.
    let mut finished = None;
    if let Some(name) = view.new_playlist.as_mut() {
        ui.horizontal(|ui| {
            let field = ui.add(egui::TextEdit::singleline(name).hint_text("The playlist's name").desired_width(320.0));
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (primary(ui, &look, "Create").clicked() || entered) && !name.trim().is_empty() {
                finished = Some(Some(name.trim().to_string()));
            }
            if secondary(ui, &look, "Cancel").clicked() {
                finished = Some(None);
            }
        });
        ui.add_space(14.0);
    }
    if let Some(made) = finished {
        view.new_playlist = None;
        if let Some(title) = made {
            view.send("createPlaylist", json!({ "title": title }));
        }
    }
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
        section_heading(ui, &look, "Noctorium playlists", Some("Kept by Noctorium, on every service"));
        for local in &lib.local {
            let first = local.tracks.first();
            let art = view.cover(first.and_then(|t| t.artwork_url.as_deref()));
            let line = format!("{} songs", local.tracks.len());
            if list_row(ui, view, state, art, &local.title, &line, None, &format!("local:{}", local.id)).clicked() {
                view.open_local(&local.id);
            }
        }
        ui.add_space(20.0);
    }
    let others: Vec<&Playlist> = lib.playlists.iter().filter(|p| !p.liked).collect();
    if !others.is_empty() {
        section_heading(ui, &look, "Playlists", None);
        for p in others {
            let art = view.cover(p.artwork_url.as_deref());
            if list_row(ui, view, state, art, &p.title, &playlist_line(p), Some(&p.provider), &p.key).clicked() {
                view.open_playlist(&p.key);
            }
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
    ui.painter().rect_filled(rect, 16.0, fill);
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
    if response.hovered() {
        ui.painter().rect_filled(rect, 12.0, look.raised);
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(10.0, 6.0))).layout(Layout::left_to_right(Align::Center)));
    cover(&mut child, &look, art.as_deref(), 52.0, 8.0);
    child.add_space(12.0);
    child.vertical(|ui| {
        ui.add_space(8.0);
        ui.label(RichText::new(name).font(look::bold(14.0)).color(look.text));
        ui.label(RichText::new(line).size(12.0).color(look.subtext));
    });
    child.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let pinned = state.library.pinned.iter().any(|k| k == key);
        if widgets::icon_button_text(ui, &look, "📌", 32.0, if pinned { "Unpin" } else { "Pin to the top" }).clicked() {
            view.send("togglePin", json!({ "key": key }));
        }
        if pinned {
            ui.painter().circle_filled(ui.min_rect().right_bottom() + vec2(-16.0, -2.0), 2.0, look.accent);
        }
        match provider {
            Some(p) => widgets::badge(ui, &look, p, 16.0),
            None => widgets::noctorium_badge(ui, 16.0),
        }
    });
    crate::app::labelled(&response, name);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The head of a playlist's page: its cover, name, line, Play and Shuffle.
fn detail_head(ui: &mut Ui, view: &View, art: Option<String>, kind: &str, name: &str, line: &str, round: bool) -> (bool, bool) {
    let look = view.look;
    let mut pressed = (false, false);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        cover(ui, &look, art.as_deref(), 180.0, if round { 90.0 } else { 16.0 });
        ui.add_space(22.0);
        ui.vertical(|ui| {
            ui.add_space(40.0);
            ui.label(RichText::new(kind).size(12.0).color(look.subtext));
            ui.label(RichText::new(name).font(look::bold(30.0)).color(look.text));
            ui.label(RichText::new(line).color(look.subtext));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                pressed.0 = primary(ui, &look, "▶  Play").clicked();
                pressed.1 = secondary(ui, &look, "🔀  Shuffle").clicked();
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
    let (play, shuffle) = detail_head(ui, view, art, &kind, &open.title, &line, false);
    if play || shuffle {
        view.send("playPlaylist", json!({ "key": open.key, "shuffle": shuffle }));
    }
    if state.library.open_loading && tracks.is_empty() {
        ui.spinner();
    }
    for (i, track) in tracks.iter().enumerate() {
        if track_row(ui, view, state, track, Some(i + 1)) {
            view.send("playPlaylist", json!({ "key": open.key, "startAt": track.key }));
        }
        ui.add_space(7.0);
    }
}

fn local_page(ui: &mut Ui, view: &mut View, state: &State, local: &LocalPlaylist) {
    let look = view.look;
    if back(ui, &look) {
        view.send("closeLocal", json!({}));
        return;
    }
    let art = view.cover(local.artwork_url.as_deref().or(local.tracks.first().and_then(|t| t.artwork_url.as_deref())));
    let (play, shuffle) = detail_head(ui, view, art, "Noctorium playlist", &local.title, &format!("{} songs", local.tracks.len()), false);
    if play || shuffle {
        view.send("playLocal", json!({ "id": local.id, "shuffle": shuffle }));
    }
    if local.tracks.is_empty() {
        ui.label(RichText::new("No songs yet: add some from any song's menu.").color(look.subtext));
    }
    for (i, track) in local.tracks.iter().enumerate() {
        if track_row(ui, view, state, track, Some(i + 1)) {
            view.send("playLocal", json!({ "id": local.id, "startAt": track.key }));
        }
        ui.add_space(7.0);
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
    let (play, shuffle) = detail_head(ui, view, art, "Artist", &artist.name, &line.join(" · "), true);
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
        playlist_shelf(ui, view, &format!("artist-{}", row.title), &row.title, None, &row.playlists);
    }
}

// -------------------------------------------------------------------------------------------------- Downloads

fn downloads(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let d = &state.downloads;
    title(ui, &look, "Downloads");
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
                    ui.label(RichText::new(line).size(12.0).color(if failed { look.error } else { look.subtext }));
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
            empty(ui, &look, "Nothing downloaded", "Download a song from its menu, and it plays here without the network.");
        }
        return;
    }
    ui.horizontal(|ui| {
        if primary(ui, &look, "▶  Play all").clicked() {
            view.send("playDownloads", json!({}));
        }
        if secondary(ui, &look, "Delete all").clicked() {
            view.send("deleteAllDownloads", json!({}));
        }
        let bytes: u64 = d.entries.iter().map(|e| e.bytes).sum();
        ui.label(RichText::new(format!("{} songs · {:.1} MB", d.entries.len(), bytes as f64 / 1_048_576.0)).color(look.subtext));
    });
    ui.add_space(14.0);
    for (i, entry) in d.entries.iter().enumerate() {
        let track = &entry.track;
        if track_row(ui, view, state, track, Some(i + 1)) {
            view.send("playDownloads", json!({ "startAt": track.key }));
        }
        ui.horizontal(|ui| {
            ui.add_space(52.0);
            ui.label(RichText::new(format!("{:.1} MB", entry.bytes as f64 / 1_048_576.0)).size(11.0).color(look.subtext));
            if ui.small_button("Delete").clicked() {
                view.send("deleteDownload", json!({ "key": track.key }));
            }
        });
        ui.add_space(7.0);
    }
}

// ------------------------------------------------------------------------------------------------ Now playing

/// Now playing, in its Standard layout: the song large on the left -- cover, title, artists, the seek bar and the
/// controls -- and the panel on the right, Up next or Lyrics.
fn now_playing(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let Some(track) = state.current().cloned() else {
        empty(ui, &look, "Nothing playing", "Choose a track, then click the player to open this view.");
        return;
    };
    // The lyrics follow the song, asked for once each.
    if view.lyrics_tab && view.lyrics_asked.as_deref() != Some(&track.key) && !crate::lyrics_are_for(state.lyrics.track_key.as_deref(), &track) {
        view.lyrics_asked = Some(track.key.clone());
        view.with_track("lyrics", &track);
    }
    let full = ui.available_rect_before_wrap().shrink2(vec2(4.0, 20.0));
    let wide = full.width() >= 840.0;
    let panel_width = if wide { 380.0_f32.min(full.width() * 0.42) } else { 0.0 };
    let hero = egui::Rect::from_min_max(full.min, egui::pos2(full.right() - panel_width - if wide { 20.0 } else { 0.0 }, if wide { full.bottom() } else { full.top() + 360.0 }));
    let panel = if wide { egui::Rect::from_min_max(egui::pos2(full.right() - panel_width, full.top()), full.max) } else { egui::Rect::from_min_max(egui::pos2(full.left(), hero.bottom() + 14.0), full.max) };
    glass(ui, &look, hero);
    let mut h = ui.new_child(egui::UiBuilder::new().max_rect(hero.shrink(24.0)).layout(Layout::top_down(Align::Center)));
    hero_block(&mut h, view, state, &track);
    glass(ui, &look, panel);
    let mut p = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(16.0)).layout(Layout::top_down(Align::Min)));
    p.horizontal(|ui| {
        if chip(ui, &look, "Up next", !view.lyrics_tab).clicked() {
            view.lyrics_tab = false;
        }
        if chip(ui, &look, "Lyrics", view.lyrics_tab).clicked() {
            view.lyrics_tab = true;
        }
    });
    p.add_space(12.0);
    if view.lyrics_tab {
        lyrics(&mut p, view, state, &track);
    } else {
        up_next(&mut p, view, state);
    }
}

fn glass(ui: &Ui, look: &Look, rect: egui::Rect) {
    ui.painter().rect(rect, 24.0, look.card.gamma_multiply(0.7), Stroke::new(1.0_f32, look.line.gamma_multiply(0.6)), egui::StrokeKind::Inside);
}

fn hero_block(ui: &mut Ui, view: &mut View, state: &State, track: &Track) {
    let look = view.look;
    let side = (ui.available_height() - 190.0).min(ui.available_width()).clamp(120.0, 420.0);
    ui.add_space(((ui.available_height() - side - 190.0) / 2.0).max(0.0));
    cover(ui, &look, view.cover(track.artwork_url.as_deref()).as_deref(), side, 20.0);
    ui.add_space(18.0);
    ui.add(egui::Label::new(RichText::new(&track.title).font(look::bold(26.0)).color(look.text)).truncate());
    ui.horizontal(|ui| {
        let width = ui.available_width();
        ui.add_space((width / 2.0 - 120.0).max(0.0));
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, artist) in track.artists.iter().enumerate() {
            if i > 0 {
                ui.label(RichText::new(", ").size(16.0).color(look.subtext));
            }
            if ui.add(egui::Label::new(RichText::new(&artist.name).size(16.0).color(look.subtext)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                view.open_artist(track, &artist.name);
            }
        }
        ui.add_space(6.0);
        widgets::badge(ui, &look, &track.provider, 16.0);
    });
    ui.add_space(12.0);
    let width = ui.available_width().min(520.0);
    ui.allocate_ui(vec2(width, 24.0), |ui| widgets::seek_bar(ui, view, state, width));
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let row = 40.0 * 4.0 + 56.0 + 40.0 + 16.0;
        ui.add_space(((ui.available_width() - row) / 2.0).max(0.0));
        if icon_button(ui, &look, Icon::Shuffle, 40.0, state.queue.shuffle, "Shuffle").clicked() {
            view.send("shuffle", json!({}));
        }
        if icon_button(ui, &look, Icon::Previous, 40.0, false, "Previous track").clicked() {
            view.send("previous", json!({}));
        }
        let status = state.playback.status.as_str();
        if play_button(ui, &look, status == "playing", status == "resolving", 56.0).clicked() {
            view.send("toggle", json!({}));
        }
        if icon_button(ui, &look, Icon::Next, 40.0, false, "Next track").clicked() {
            view.send("next", json!({}));
        }
        let repeat = state.queue.repeat.to_lowercase();
        if icon_button(ui, &look, if repeat == "one" { Icon::RepeatOne } else { Icon::Repeat }, 40.0, repeat != "off" && !repeat.is_empty(), "Repeat").clicked() {
            view.send("repeat", json!({}));
        }
        widgets::like_button(ui, view, state, track, 40.0);
    });
    if let Some(format) = &state.playback.format {
        ui.label(RichText::new(format).size(11.0).color(look.faint));
    }
}

/// What plays after this song, as `UpNextPanel`: a click jumps there.
fn up_next(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let queue = &state.queue;
    let current = usize::try_from(queue.current_index).ok();
    let after: Vec<(usize, &Track)> = queue.tracks.iter().enumerate().filter(|(i, _)| current.is_none_or(|c| *i > c)).collect();
    egui::ScrollArea::vertical().id_salt("up-next").auto_shrink([false, false]).show(ui, |ui| {
        if after.is_empty() && queue.suggestions.is_empty() {
            ui.label(RichText::new("Nothing after this song.").color(look.subtext));
        }
        for (index, track) in after {
            if small_row(ui, view, track).clicked() {
                view.send("jump", json!({ "index": index }));
            }
        }
        if !queue.suggestions.is_empty() {
            ui.add_space(12.0);
            ui.label(RichText::new(queue.suggestions_from.clone().map_or("Autoplay".into(), |f| format!("Autoplay · from {f}"))).font(look::bold(13.0)).color(look.subtext));
            ui.add_space(6.0);
            for (i, track) in queue.suggestions.iter().enumerate() {
                let row = small_row(ui, view, track);
                if row.clicked() && i == 0 {
                    view.send("playSuggestion", json!({}));
                }
            }
        }
    });
}

fn small_row(ui: &mut Ui, view: &mut View, track: &Track) -> egui::Response {
    let look = view.look;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 10.0, look.raised);
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 6.0))).layout(Layout::left_to_right(Align::Center)));
    cover(&mut child, &look, view.cover(track.artwork_url.as_deref()).as_deref(), 40.0, 7.0);
    child.add_space(10.0);
    child.vertical(|ui| {
        ui.add(egui::Label::new(RichText::new(&track.title).font(look::bold(13.0)).color(look.text)).truncate().selectable(false));
        ui.add(egui::Label::new(RichText::new(&track.artist_line).size(11.0).color(look.subtext)).truncate().selectable(false));
    });
    crate::app::labelled(&response, &track.title);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The line sung now: the last whose start has passed.
pub fn line_now(starts: &[Option<u64>], position: u64) -> Option<usize> {
    starts.iter().enumerate().rev().find(|(_, s)| s.is_some_and(|s| s <= position)).map(|(i, _)| i)
}

/// The lyrics, as `LyricsPanel`: the source, then the lines, the one sung lit and kept in view; a timed line seeks there.
fn lyrics(ui: &mut Ui, view: &mut View, state: &State, track: &Track) {
    let look = view.look;
    let lyrics = &state.lyrics;
    let ours = crate::lyrics_are_for(lyrics.track_key.as_deref(), track);
    if lyrics.loading || !ours {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Finding the lyrics…").color(look.subtext));
        });
        return;
    }
    // The sources, to choose among.
    if lyrics.sources.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            let shown = lyrics.shown().map(|s| s.provider.clone());
            for source in &lyrics.sources {
                let found = !source.lines.is_empty();
                let label = if found { source.name.clone() } else { format!("{} ×", source.name) };
                if chip(ui, &look, &label, shown.as_deref() == Some(&source.provider)).clicked() && found {
                    view.send("lyricsProvider", json!({ "provider": source.provider }));
                }
            }
        });
        ui.add_space(10.0);
    }
    let Some(source) = lyrics.shown() else {
        ui.label(RichText::new(lyrics.error.clone().unwrap_or_else(|| "No lyrics found for this song.".into())).color(look.subtext));
        if ui.button("Look again").clicked() {
            view.send("lyrics", json!({ "track": track_json(track), "force": true }));
        }
        return;
    };
    let starts: Vec<Option<u64>> = source.lines.iter().map(|l| l.start_ms).collect();
    let now = if source.synced { line_now(&starts, state.position_ms()) } else { None };
    egui::ScrollArea::vertical().id_salt(("lyrics", &track.key)).auto_shrink([false, false]).show(ui, |ui| {
        for (i, line) in source.lines.iter().enumerate() {
            let lit = now == Some(i);
            let colour = if lit { look.text } else if now.is_some_and(|n| i < n) { look.faint } else { look.subtext };
            let font = if lit { look::bold(20.0) } else { look::regular(18.0) };
            let text = if line.text.trim().is_empty() { "♪" } else { line.text.as_str() };
            let label = ui.add(egui::Label::new(RichText::new(text).font(font).color(colour)).wrap().sense(Sense::click()));
            if lit {
                label.scroll_to_me(Some(Align::Center));
            }
            if let (true, Some(start)) = (label.clicked(), line.start_ms) {
                view.send("seek", json!({ "positionMs": start }));
            }
            ui.add_space(8.0);
        }
        if let Some(by) = &source.attribution {
            ui.add_space(10.0);
            ui.label(RichText::new(by).size(11.0).color(look.faint));
        }
    });
}

// ------------------------------------------------------------------------------------------------------ Queue

/// The queue, as `QueueScreen`: its length, the actions, then every song, the one playing lit. Dragged by the handle a
/// song moves; ✕ takes it out; a click jumps there. Autoplay's suggestions after.
fn queue(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let queue = &state.queue;
    ui.add_space(28.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Queue").font(look::bold(32.0)).color(look.text));
        ui.add_space(12.0);
        let total = if queue.duration_ms > 0 { format!(" · {}", clock(queue.duration_ms)) } else { String::new() };
        ui.label(RichText::new(format!("{} songs{total}", queue.tracks.len())).color(look.subtext));
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        for (label, kind) in [("Shuffle upcoming", "shuffleUpcoming"), ("Clear upcoming", "clearUpcoming"), ("Clear all but this", "clearAllButCurrent"), ("Clear", "clearQueue")] {
            if secondary(ui, &look, label).clicked() {
                view.send(kind, json!({}));
            }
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
        for (index, track) in queue.tracks.iter().enumerate() {
            let playing = current == Some(index);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
            let fill = if playing { look.wash(0.2) } else if response.hovered() { look.raised } else { look.card.gamma_multiply(0.55) };
            ui.painter().rect_filled(rect, 12.0, fill);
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
            child.add_sized(vec2(28.0, 40.0), egui::Label::new(RichText::new((index + 1).to_string()).color(if playing { look.accent } else { look.subtext })));
            cover(&mut child, &look, view.cover(track.artwork_url.as_deref()).as_deref(), 40.0, 7.0);
            child.add_space(10.0);
            child.allocate_ui(vec2((child.available_width() - 120.0).max(60.0), 40.0), |ui| {
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(&track.title).font(look::bold(13.0)).color(if playing { look.accent } else { look.text })).truncate().selectable(false));
                    ui.add(egui::Label::new(RichText::new(&track.artist_line).size(11.0).color(look.subtext)).truncate().selectable(false));
                });
            });
            child.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button_text(ui, &look, "×", 30.0, "Remove from the queue").clicked() {
                    view.send("removeQueue", json!({ "index": index }));
                }
                if let Some(ms) = track.duration_ms {
                    ui.label(RichText::new(clock(ms)).size(12.0).color(look.subtext));
                }
                widgets::badge(ui, &look, &track.provider, 14.0);
            });
            crate::app::labelled(&response, &track.title);
            if response.clicked() {
                view.send("jump", json!({ "index": index }));
            }
            response.context_menu(|ui| widgets::track_menu(ui, view, state, track));
            ui.add_space(6.0);
        }
        if !queue.suggestions.is_empty() {
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                section_heading(ui, &look, "Autoplay", queue.suggestions_from.as_deref());
                if ui.button("Refresh").clicked() {
                    view.send("refreshSuggestions", json!({}));
                }
            });
            for (i, track) in queue.suggestions.iter().enumerate() {
                ui.horizontal(|ui| {
                    let row = ui.allocate_ui(vec2((ui.available_width() - 180.0).max(100.0), 52.0), |ui| small_row(ui, view, track)).inner;
                    if i == 0 {
                        if row.clicked() || ui.button("Play").clicked() {
                            view.send("playSuggestion", json!({}));
                        }
                        if ui.button("Keep").clicked() {
                            view.send("keepSuggestion", json!({}));
                        }
                        if ui.button("Skip").clicked() {
                            view.send("removeSuggestion", json!({}));
                        }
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
        ui.painter().rect_filled(rect, 12.0, if chosen { look.wash(0.25) } else if response.hovered() { look.raised } else { look.card });
        let symbol = match device.kind.to_lowercase().as_str() {
            "phone" | "mobile" => "📱",
            "tv" => "📺",
            "car" => "🚗",
            _ => "💻",
        };
        ui.painter().text(rect.left_center() + vec2(26.0, 0.0), egui::Align2::CENTER_CENTER, symbol, look::regular(20.0), look.text);
        ui.painter().text(rect.left_center() + vec2(52.0, 0.0), egui::Align2::LEFT_CENTER, &device.name, look::bold(14.0), look.text);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !chosen {
            view.send("playOn", json!({ "id": device.id }));
        }
        ui.add_space(8.0);
    }
}

// --------------------------------------------------------------------------------------------------- Settings

/// The settings the wire carries, changed through it; the rest are Noctorium's own window's.
fn settings(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    title(ui, &look, "Settings");
    let raw = state.raw.get("settings").cloned().unwrap_or(Value::Null);
    egui::Frame::new().fill(look.card).corner_radius(16).inner_margin(16).show(ui, |ui| {
        ui.set_width(ui.available_width().min(760.0));
        ui.label(RichText::new("Everything else is in Noctorium's own Settings: sign-ins, scrobbling, Discord, lyrics, start-up and more.").color(look.subtext));
        ui.add_space(8.0);
        if primary(ui, &look, "Open in Noctorium").clicked() {
            view.send("showWindow", json!({ "page": "settings" }));
        }
    });
    ui.add_space(20.0);

    section_heading(ui, &look, "Theme", None);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        for theme in raw["themes"].as_array().into_iter().flatten() {
            let name = theme["name"].as_str().unwrap_or_default();
            if swatch(ui, &look, theme, state.settings.theme == name).clicked() {
                view.send("theme", json!({ "name": name }));
            }
        }
    });
    ui.add_space(18.0);
    choices(ui, view, "Accent", &raw["accents"], &state.settings.accent, "accent");
    choices(ui, view, "Icons", &raw["iconSets"], &state.settings.icon_set, "iconSet");
    choices(ui, view, "Seek bar", &raw["progressBarStyles"], &state.settings.progress_bar_style, "seekBar");
    choices(ui, view, "Home", &raw["homeLayouts"], &state.settings.home_layout, "homeLayout");

    section_heading(ui, &look, "Playback", None);
    toggle(ui, view, &raw, "autoplay", "Autoplay", "Keep playing songs like these when the queue ends.");
    toggle(ui, view, &raw, "avoidRecent", "Avoid what played lately", "Autoplay leaves out songs you heard recently.");
    toggle(ui, view, &raw, "keepQueue", "Keep the queue", "The queue is still there when Noctorium opens again.");
    toggle(ui, view, &raw, "skipNonMusic", "Skip what is not music", "Intros, talk and silence in YouTube songs are skipped.");
    toggle(ui, view, &raw, "animations", "Animations", "Pages and controls move when they change.");
    ui.horizontal(|ui| {
        ui.label(RichText::new("Speed").color(look.text));
        let mut speed = raw["playbackSpeed"].as_f64().unwrap_or(1.0) as f32;
        if ui.add(egui::Slider::new(&mut speed, 0.5..=2.0).step_by(0.05).suffix("×")).drag_stopped() {
            view.send("speed", json!({ "value": speed }));
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Crossfade").color(look.text));
        let mut seconds = raw["crossfade"].as_i64().unwrap_or(0) as i32;
        if ui.add(egui::Slider::new(&mut seconds, 0..=12).suffix(" s")).drag_stopped() {
            view.send("crossfade", json!({ "seconds": seconds }));
        }
    });
    ui.add_space(20.0);
    ui.label(RichText::new(format!("Noctorium {} · Noctorium Rust {}", state.settings.version, crate::version())).size(12.0).color(look.faint));
}

/// One of the theme's swatches: its page and accent, and its name.
fn swatch(ui: &mut Ui, look: &Look, theme: &Value, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(112.0, 72.0), Sense::click());
    let field = |k: &str| crate::look::hex(theme[k].as_str().unwrap_or_default(), look.card);
    ui.painter().rect(rect, 12.0, field("background"), Stroke::new(if selected { 2.0_f32 } else { 1.0 }, if selected { look.accent } else { look.line }), egui::StrokeKind::Inside);
    ui.painter().circle_filled(rect.left_top() + vec2(22.0, 22.0), 9.0, field("accent"));
    ui.painter().rect_filled(egui::Rect::from_min_size(rect.left_top() + vec2(40.0, 16.0), vec2(56.0, 12.0)), 4.0, field("card"));
    ui.painter().text(rect.left_bottom() + vec2(12.0, -16.0), egui::Align2::LEFT_CENTER, theme["title"].as_str().unwrap_or_default(), look::regular(12.0), field("text"));
    crate::app::labelled(&response, theme["title"].as_str().unwrap_or_default());
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A setting chosen among names: chips with their titles. `list` holds names or `{name, title}`.
fn choices(ui: &mut Ui, view: &mut View, heading: &str, list: &Value, chosen: &str, command: &str) {
    let look = view.look;
    let Some(items) = list.as_array().filter(|a| !a.is_empty()) else { return };
    ui.label(RichText::new(heading).font(look::bold(15.0)).color(look.text));
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for item in items {
            let name = item.as_str().or(item["name"].as_str()).unwrap_or_default();
            let label = item["title"].as_str().map(str::to_string).unwrap_or_else(|| title_case(name));
            let response = chip(ui, &look, &label, name == chosen);
            let response = match item["description"].as_str() {
                Some(d) => response.on_hover_text(d),
                None => response,
            };
            if response.clicked() {
                view.send(command, json!({ "name": name }));
            }
        }
    });
    ui.add_space(16.0);
}

/// `ARTWORK` → `Artwork`, for a name the wire gives no title.
pub fn title_case(name: &str) -> String {
    let lower = name.replace('_', " ").to_lowercase();
    let mut chars = lower.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

fn toggle(ui: &mut Ui, view: &mut View, raw: &Value, key: &str, label: &str, description: &str) {
    let look = view.look;
    let mut on = raw[key].as_bool().unwrap_or(false);
    ui.horizontal(|ui| {
        if ui.checkbox(&mut on, RichText::new(label).color(look.text)).changed() {
            view.send(key, json!({ "on": on }));
        }
        ui.label(RichText::new(description).size(12.0).color(look.subtext));
    });
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_sung_is_the_last_begun() {
        let starts = [Some(0), Some(1000), None, Some(3000)];
        assert_eq!(line_now(&starts, 0), Some(0));
        assert_eq!(line_now(&starts, 2500), Some(1));
        assert_eq!(line_now(&starts, 9000), Some(3));
        assert_eq!(line_now(&[Some(500)], 100), None);
    }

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
