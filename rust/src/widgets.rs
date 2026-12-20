//! The pieces drawn the same way on every page: covers, the services' badges, song rows and their menus, cards, the
//! seek bar and the player bar -- each after its Kotlin counterpart.

use crate::app::{icon_button, play_button, Page, View};
use crate::icons::Icon;
use crate::look::{self, Look};
use crate::{clock, marks, track_json};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, RichText, Sense, Stroke, Ui, Vec2};
use noctorium_client::parts::{Playlist, Track};
use noctorium_client::State;
use serde_json::json;

pub const MARK_PNG: &[u8] = include_bytes!("../assets/noctorium-mark.png");
/// The icon for the window, the taskbar and Alt+Tab, drawn sharp at its own small size.
pub const WINDOW_PNG: &[u8] = include_bytes!("../assets/noctorium-window.png");

pub fn app_icon() -> egui::IconData {
    match image::load_from_memory(WINDOW_PNG) {
        Ok(decoded) => {
            let rgba = decoded.to_rgba8();
            egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() }
        }
        Err(_) => egui::IconData::default(),
    }
}

/// Noctorium's mark, beside its name at the top of the rail.
pub fn mark(ui: &mut Ui, side: f32) -> egui::Response {
    ui.add(
        egui::Image::from_bytes("bytes://noctorium-mark.png", MARK_PNG)
            .fit_to_exact_size(Vec2::splat(side))
            .corner_radius((side * 11.0 / 34.0) as u8),
    )
}

/// The part of a cover to show square: YouTube's thumbnails are letterboxed around a square cover.
fn square_uv(url: &str) -> Rect {
    let lower = url.to_lowercase();
    if lower.contains("ytimg.com%2fvi") || lower.contains("ytimg.com/vi") {
        if lower.contains("hqdefault") || lower.contains("sddefault") || lower.contains("%2fdefault.jpg") {
            return Rect::from_min_max(pos2(0.21875, 0.125), pos2(0.78125, 0.875));
        }
        if lower.contains("mqdefault") || lower.contains("maxresdefault") || lower.contains("hq720") {
            return Rect::from_min_max(pos2(0.21875, 0.0), pos2(0.78125, 1.0));
        }
    }
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
}

/// A cover in `rect`, or a note on a tinted tile where there is none.
pub fn paint_cover(ui: &Ui, look: &Look, cover: Option<&str>, rect: Rect, radius: f32, fallback: &str) {
    ui.painter().rect_filled(rect, radius, look.wash(0.22));
    match cover {
        Some(url) => {
            egui::Image::new(url.to_string()).uv(square_uv(url)).corner_radius(radius as u8).show_loading_spinner(false).paint_at(ui, rect);
        }
        None => {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, fallback, look::regular(rect.height() * 0.45), look.subtext);
        }
    }
}

pub fn cover(ui: &mut Ui, look: &Look, cover: Option<&str>, size: f32, radius: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    paint_cover(ui, look, cover, rect, radius, "♪");
    response
}

/// Which service something is from: its mark, in the service's colour (Tidal's black in the writing's colour).
pub fn badge(ui: &mut Ui, look: &Look, provider: &str, size: f32) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static MADE: OnceLock<Mutex<HashMap<String, &'static [u8]>>> = OnceLock::new();
    let fill = if provider == "TIDAL" {
        format!("#{:02X}{:02X}{:02X}", look.text.r(), look.text.g(), look.text.b())
    } else {
        marks::colour(provider).to_string()
    };
    let uri = format!("bytes://mark-{provider}-{}.svg", fill.trim_start_matches('#'));
    let bytes = *MADE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).entry(uri.clone()).or_insert_with(|| {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {v} {v}" width="48" height="48"><path fill="{fill}" d="{d}"/></svg>"#,
            v = marks::VIEWPORT,
            d = marks::path(provider),
        );
        Box::leak(svg.into_bytes().into_boxed_slice())
    });
    ui.add(egui::Image::from_bytes(uri, bytes).fit_to_exact_size(Vec2::splat(size))).on_hover_text(marks::name(provider));
}

/// Noctorium's own playlists' badge: the mark, small.
pub fn noctorium_badge(ui: &mut Ui, size: f32) {
    ui.add(egui::Image::from_bytes("bytes://noctorium-mark.png", MARK_PNG).fit_to_exact_size(Vec2::splat(size)).corner_radius(3))
        .on_hover_text("Noctorium");
}

/// A playlist in the rail: its cover (the heart for liked songs), its name, a pin if pinned, and its service's badge.
#[allow(clippy::too_many_arguments)]
pub fn sidebar_playlist(ui: &mut Ui, look: &Look, cover: Option<String>, title: &str, provider: Option<&str>, pinned: bool, liked: bool, compact: bool) -> egui::Response {
    let height = if compact { 26.0 } else { 36.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 8.0, look.raised);
    }
    let side = if compact { 18.0 } else { 22.0 };
    let icon = Rect::from_min_size(pos2(rect.left() + 12.0, rect.center().y - side / 2.0), Vec2::splat(side));
    if liked {
        ui.painter().rect_filled(icon, 4.0, look.wash(0.4));
        crate::icons::paint(ui.painter(), icon.shrink(side * 0.18), Icon::HeartFilled, look.text);
    } else {
        paint_cover(ui, look, cover.as_deref(), icon, 4.0, "♫");
    }
    let badge_room = if compact { 0.0 } else { 24.0 };
    let pin_room = if pinned { 16.0 } else { 0.0 };
    let text_rect = Rect::from_min_max(pos2(icon.right() + 8.0, rect.top()), pos2(rect.right() - badge_room - pin_room, rect.bottom()));
    let galley = ui.painter().layout(title.to_string(), look::regular(13.0), look.subtext, text_rect.width().max(10.0));
    let row = galley.rows.first().map(|r| r.text()).unwrap_or_default();
    let shown = if galley.rows.len() > 1 { format!("{}…", row.trim_end()) } else { row };
    ui.painter().with_clip_rect(text_rect).text(pos2(text_rect.left(), rect.center().y), Align2::LEFT_CENTER, shown, look::regular(13.0), look.subtext);
    if pinned {
        ui.painter().text(pos2(text_rect.right() + 8.0, rect.center().y), Align2::CENTER_CENTER, "📌", look::regular(10.0), look.accent);
    }
    if !compact {
        let place = Rect::from_center_size(pos2(rect.right() - 12.0, rect.center().y), Vec2::splat(14.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place));
        match provider {
            Some(p) => badge(&mut child, look, p, 14.0),
            None => noctorium_badge(&mut child, 14.0),
        }
    }
    crate::app::labelled(&response, title);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A page's title, as `ScreenTitle`.
pub fn title(ui: &mut Ui, look: &Look, text: &str) {
    ui.add_space(28.0);
    ui.label(RichText::new(text).font(look::bold(32.0)).color(look.text));
    ui.add_space(14.0);
}

/// A shelf's heading and the line under it.
pub fn section_heading(ui: &mut Ui, look: &Look, title: &str, subtitle: Option<&str>) {
    ui.label(RichText::new(title).font(look::bold(21.0)).color(look.text));
    if let Some(sub) = subtitle.filter(|s| !s.is_empty()) {
        ui.label(RichText::new(sub).size(13.0).color(look.subtext));
    }
    ui.add_space(10.0);
}

/// A page with nothing on it yet, and why.
pub fn empty(ui: &mut Ui, look: &Look, title: &str, subtitle: &str) {
    ui.add_space(60.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).font(look::bold(22.0)).color(look.text));
        ui.add_space(6.0);
        ui.label(RichText::new(subtitle).color(look.subtext));
    });
}

/// A chip: a rounded choice, lit when chosen.
pub fn chip(ui: &mut Ui, look: &Look, text: &str, selected: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), look::regular(13.0), look.text);
    let size = vec2(galley.size().x + 24.0, 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let (fill, stroke, colour) = if selected {
        (look.wash(0.35), Stroke::NONE, look.text)
    } else if response.hovered() {
        (look.raised, Stroke::new(1.0_f32, look.line), look.text)
    } else {
        (Color32::TRANSPARENT, Stroke::new(1.0_f32, look.line), look.subtext)
    };
    ui.painter().rect(rect, 10.0, fill, stroke, egui::StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, look::regular(13.0), colour);
    crate::app::labelled(&response, text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A filled button in the accent, for Play and the like.
pub fn primary(ui: &mut Ui, look: &Look, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(look.on_accent).font(look::bold(14.0))).fill(look.accent).corner_radius(20).min_size(vec2(96.0, 38.0)))
}

/// An outlined button beside a primary one.
pub fn secondary(ui: &mut Ui, look: &Look, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(look.text)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0_f32, look.line)).corner_radius(20).min_size(vec2(80.0, 38.0)))
}

/// The heart, which likes the song on its service through Noctorium.
pub fn like_button(ui: &mut Ui, view: &mut View, state: &State, track: &Track, size: f32) {
    let liked = state.is_liked(track);
    let icon = if liked { Icon::HeartFilled } else { Icon::Heart };
    if icon_button(ui, &view.look, icon, size, liked, if liked { "Unlike" } else { "Like" }).clicked() {
        view.with_track("like", track);
    }
}

/// What a song's menu offers, as the Kotlin `SongMenu` (the parts Noctorium does).
pub fn track_menu(ui: &mut Ui, view: &mut View, state: &State, track: &Track) {
    if ui.button("Play next").clicked() {
        view.with_track("playNext", track);
        ui.close();
    }
    if ui.button("Add to queue").clicked() {
        view.with_track("addToQueue", track);
        ui.close();
    }
    if ui.button("Start radio").clicked() {
        view.with_track("radio", track);
        ui.close();
    }
    ui.menu_button("Add to playlist", |ui| {
        if ui.button("New playlist with this song").clicked() {
            view.send("createPlaylist", json!({ "title": track.title, "track": track_json(track) }));
            ui.close();
        }
        for local in &state.library.local {
            if ui.button(&local.title).clicked() {
                view.send("addToPlaylist", json!({ "track": track_json(track), "localId": local.id }));
                ui.close();
            }
        }
        for playlist in state.library.playlists.iter().filter(|p| p.editable && p.provider == track.provider) {
            if ui.button(&playlist.title).clicked() {
                view.send("addToPlaylist", json!({ "track": track_json(track), "key": playlist.key }));
                ui.close();
            }
        }
    });
    for artist in &track.artists {
        if ui.button(format!("Go to {}", artist.name)).clicked() {
            view.open_artist(track, &artist.name);
            ui.close();
        }
    }
    let liked = state.is_liked(track);
    if ui.button(if liked { "Unlike" } else { "Like" }).clicked() {
        view.with_track("like", track);
        ui.close();
    }
    if ui.button("Pin to Home").clicked() {
        view.with_track("pin", track);
        ui.close();
    }
    if ui.button("Download").clicked() {
        view.with_track("download", track);
        ui.close();
    }
    if ui.button("Copy link").clicked() {
        view.with_track("copyLink", track);
        ui.close();
    }
}

/// The artists under a song, each name opening their page.
fn artist_line(ui: &mut Ui, view: &mut View, track: &Track, size: f32) {
    let look = view.look;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if track.artists.is_empty() {
            ui.label(RichText::new(&track.artist_line).size(size).color(look.subtext));
            return;
        }
        for (i, artist) in track.artists.iter().enumerate() {
            if i > 0 {
                ui.label(RichText::new(", ").size(size).color(look.subtext));
            }
            let name = ui.add(egui::Label::new(RichText::new(&artist.name).size(size).color(look.subtext)).sense(Sense::click()).truncate());
            if name.hovered() {
                ui.painter().hline(name.rect.x_range(), name.rect.bottom(), Stroke::new(1.0_f32, look.subtext));
            }
            if name.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                view.open_artist(track, &artist.name);
            }
        }
    });
}

/// A song in a list, as `TrackRow`: its number or cover, title and artists, service, length, heart and menu. True when
/// it was clicked to play.
pub fn track_row(ui: &mut Ui, view: &mut View, state: &State, track: &Track, number: Option<usize>) -> bool {
    let look = view.look;
    let playing = state.current().is_some_and(|c| c.key == track.key);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 60.0), Sense::click());
    let hovered = ui.rect_contains_pointer(rect);
    ui.painter().rect_filled(rect, 12.0, if playing { look.wash(0.18) } else if hovered { look.raised } else { look.card.gamma_multiply(0.55) });
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let ui = &mut child;
    if let Some(n) = number {
        ui.add_sized(vec2(28.0, 44.0), egui::Label::new(RichText::new(n.to_string()).color(if playing { look.accent } else { look.subtext })));
    }
    cover(ui, &look, view.cover(track.artwork_url.as_deref()).as_deref(), 44.0, 8.0);
    ui.add_space(10.0);
    let right = 34.0 * 2.0 + 60.0 + 26.0;
    ui.allocate_ui(vec2((ui.available_width() - right).max(60.0), 44.0), |ui| {
        ui.vertical(|ui| {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(&track.title).font(look::bold(14.0)).color(if playing { look.accent } else { look.text })).truncate().selectable(false));
            artist_line(ui, view, track, 12.0);
        });
    });
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let menu = icon_button_text(ui, &look, "•••", 34.0, "More");
        egui::Popup::menu(&menu).show(|ui| track_menu(ui, view, state, track));
        like_button(ui, view, state, track, 34.0);
        if let Some(ms) = track.duration_ms {
            ui.label(RichText::new(clock(ms)).size(12.0).color(look.subtext));
        }
        ui.add_space(8.0);
        badge(ui, &look, &track.provider, 16.0);
    });
    crate::app::labelled(&response, &track.title);
    response.context_menu(|ui| track_menu(ui, view, state, track));
    response.clicked()
}

/// A round button with a symbol in it: the menu's dots.
pub fn icon_button_text(ui: &mut Ui, look: &Look, symbol: &str, size: f32, hint: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if response.hovered() {
        ui.painter().circle_filled(rect.center(), size / 2.0, look.raised);
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, symbol, look::bold(size * 0.5), look.subtext);
    crate::app::labelled(&response, hint);
    response.on_hover_text(hint)
}

/// A card for a song or a playlist: the cover, its title and the line under it, and the service's badge.
pub fn card(ui: &mut Ui, look: &Look, cover_url: Option<&str>, title: &str, line: &str, provider: Option<&str>, size: f32) -> egui::Response {
    let response = ui
        .allocate_ui(vec2(size, size + 52.0), |ui| {
            ui.set_width(size);
            ui.vertical(|ui| {
                let art = cover(ui, look, cover_url, size, 14.0);
                if let Some(p) = provider {
                    let place = Rect::from_min_size(art.rect.right_top() + vec2(-26.0, 8.0), Vec2::splat(18.0));
                    ui.painter().circle_filled(place.center(), 13.0, look.page.gamma_multiply(0.75));
                    badge(&mut ui.new_child(egui::UiBuilder::new().max_rect(place)), look, p, 16.0);
                }
                if art.hovered() {
                    ui.painter().circle_filled(art.rect.right_bottom() + vec2(-26.0, -26.0), 18.0, look.accent);
                    crate::icons::paint(ui.painter(), Rect::from_center_size(art.rect.right_bottom() + vec2(-26.0, -26.0), Vec2::splat(16.0)), Icon::Play, look.on_accent);
                }
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(title).font(look::bold(13.0)).color(look.text)).truncate().selectable(false));
                ui.add(egui::Label::new(RichText::new(line).size(12.0).color(look.subtext)).truncate().selectable(false));
            });
        })
        .response;
    let response = response.interact(Sense::click());
    crate::app::labelled(&response, title);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// What a playlist's card says under its title: who made it and how many songs.
pub fn playlist_line(playlist: &Playlist) -> String {
    let count = playlist.track_count.map(|n| format!("{n} songs"));
    [playlist.owner_name.clone(), count].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// A row of cards that scrolls sideways.
pub fn shelf(ui: &mut Ui, id: impl std::hash::Hash, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::horizontal().id_salt(id).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            add(ui);
        });
    });
    ui.add_space(22.0);
}

/// Back, as each detail page has it.
pub fn back(ui: &mut Ui, look: &Look) -> bool {
    ui.add_space(16.0);
    ui.add(egui::Button::new(RichText::new("←  Back").color(look.subtext)).fill(Color32::TRANSPARENT).corner_radius(10)).clicked()
}

/// The seek bar with the times at each end, as `PlaybackProgressBar` (Minimal): a hairline and a dot. Held, it
/// follows the pointer; let go, Noctorium seeks there.
pub fn seek_bar(ui: &mut Ui, view: &mut View, state: &State, width: f32) {
    let look = view.look;
    let duration = state.playback.duration_ms.max(state.current().and_then(|t| t.duration_ms).unwrap_or(0));
    let position = state.position_ms();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let held = view.seeking.map(|f| (f * duration as f32) as u64);
        ui.label(RichText::new(clock(held.unwrap_or(position))).size(11.0).color(look.subtext));
        let (rect, response) = ui.allocate_exact_size(vec2((width - 100.0).max(60.0), 20.0), Sense::click_and_drag());
        crate::app::labelled(&response, "Seek");
        let fraction_at = |x: f32| ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        if duration > 0 {
            if let Some(p) = response.interact_pointer_pos() {
                if response.dragged() || response.is_pointer_button_down_on() {
                    view.seeking = Some(fraction_at(p.x));
                }
            }
            if response.drag_stopped() || response.clicked() {
                let at = view.seeking.take().or(response.interact_pointer_pos().map(|p| fraction_at(p.x)));
                if let Some(f) = at {
                    view.send("seek", json!({ "positionMs": (f * duration as f32) as u64 }));
                }
            }
        }
        let fraction = view.seeking.unwrap_or(if duration > 0 { position as f32 / duration as f32 } else { 0.0 }).clamp(0.0, 1.0);
        let y = rect.center().y;
        let hot = response.hovered() || response.dragged();
        let thickness: f32 = if hot { 4.0 } else { 3.0 };
        ui.painter().line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(thickness, look.line));
        let x = rect.left() + rect.width() * fraction;
        ui.painter().line_segment([pos2(rect.left(), y), pos2(x, y)], Stroke::new(thickness, look.accent));
        ui.painter().circle_filled(pos2(x, y), if hot { 7.0 } else { 5.0 }, look.accent);
        ui.label(RichText::new(if duration > 0 { clock(duration) } else { "--:--".into() }).size(11.0).color(look.subtext));
    });
}

/// The player bar, Inline as the Kotlin desktop draws it by default: shuffle, previous, play, next, repeat, the heart,
/// then the song (opening Now playing), the seek bar across the rest, and volume and the queue at the end.
pub fn player_bar(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let full = ui.max_rect();
    ui.painter().hline(full.x_range(), full.top(), Stroke::new(1.0_f32, look.accent.gamma_multiply(0.22)));
    let current = state.current().cloned();
    let queue = &state.queue;
    let narrow = full.width() < 900.0;
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(full.shrink2(vec2(14.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let ui = &mut row;
    ui.spacing_mut().item_spacing.x = 2.0;
    if icon_button(ui, &look, Icon::Shuffle, 34.0, queue.shuffle, "Shuffle").clicked() {
        view.send("shuffle", json!({}));
    }
    if icon_button(ui, &look, Icon::Previous, 34.0, false, "Previous track").clicked() {
        view.send("previous", json!({}));
    }
    let status = state.playback.status.as_str();
    if play_button(ui, &look, status == "playing", status == "resolving", 42.0).clicked() && current.is_some() {
        view.send("toggle", json!({}));
    }
    if icon_button(ui, &look, Icon::Next, 34.0, false, "Next track").clicked() {
        view.send("next", json!({}));
    }
    let repeat = queue.repeat.to_lowercase();
    let repeat_icon = if repeat == "one" { Icon::RepeatOne } else { Icon::Repeat };
    if icon_button(ui, &look, repeat_icon, 34.0, repeat != "off" && !repeat.is_empty(), "Repeat").clicked() {
        view.send("repeat", json!({}));
    }
    if let Some(track) = &current {
        like_button(ui, view, state, track, 34.0);
        if !narrow {
            let more = crate::widgets::icon_button_text(ui, &look, "•••", 34.0, "More");
            egui::Popup::menu(&more).show(|ui| track_menu(ui, view, state, track));
        }
    }
    ui.add_space(14.0);
    let song_width = if full.width() < 680.0 { 128.0 } else if narrow { 176.0 } else { 230.0 };
    let song = ui
        .allocate_ui(vec2(song_width, 44.0), |ui| {
            ui.set_width(song_width);
            ui.horizontal(|ui| {
                let art = current.as_ref().and_then(|t| view.cover(t.artwork_url.as_deref()));
                cover(ui, &look, art.as_deref(), 40.0, 7.0);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    let title = current.as_ref().map_or("Nothing playing", |t| t.title.as_str());
                    ui.add(egui::Label::new(RichText::new(title).font(look::bold(13.0)).color(look.text)).truncate().selectable(false));
                    match (&state.playback.error, &current) {
                        (Some(error), _) if status == "error" => {
                            ui.add(egui::Label::new(RichText::new(error).size(11.0).color(look.error)).truncate());
                        }
                        (_, Some(t)) => {
                            ui.add(egui::Label::new(RichText::new(&t.artist_line).size(11.0).color(look.subtext)).truncate().selectable(false));
                        }
                        _ => {}
                    }
                });
            });
        })
        .response
        .interact(Sense::click());
    if song.clicked() && current.is_some() {
        view.page = Page::NowPlaying;
    }
    if let Some(track) = &current {
        song.context_menu(|ui| track_menu(ui, view, state, track));
    }
    ui.add_space(16.0);
    let tools = 34.0 + 34.0 + 90.0 + 16.0;
    seek_bar(ui, view, state, (ui.available_width() - tools).max(120.0));
    ui.add_space(12.0);
    // Volume: the speaker mutes, the slider sets it.
    let volume = state.playback.volume;
    let icon = if state.playback.muted || volume <= 0.0 { Icon::Mute } else if volume < 0.5 { Icon::VolumeLow } else { Icon::Volume };
    if icon_button(ui, &look, icon, 34.0, false, if state.playback.muted { "Unmute" } else { "Mute" }).clicked() {
        view.send("mute", json!({}));
    }
    let mut level = volume;
    ui.spacing_mut().slider_width = 80.0;
    if ui.add(egui::Slider::new(&mut level, 0.0..=1.0).show_value(false)).changed() {
        view.send("volume", json!({ "value": level }));
    }
    let lit = view.page == Page::Queue;
    let queue_button = icon_button(ui, &look, Icon::Queue, 34.0, lit, &format!("Queue ({} songs)", queue.tracks.len()));
    if queue_button.clicked() {
        view.page = if lit { Page::NowPlaying } else { Page::Queue };
    }
}
