//! The pieces drawn the same way on every page: covers, the services' badges, song rows and their menus, and cards,
//! each after its Kotlin counterpart.

use crate::app::{icon_button, View};
use crate::icons::{self, Icon};
use crate::look::{self, Look};
use crate::{clock, covers, marks};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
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
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    paint_mark(ui, rect);
    response
}

fn paint_mark(ui: &Ui, rect: Rect) {
    let texture = covers::embedded(ui.ctx(), MARK_PNG, (rect.width() * ui.ctx().pixels_per_point()).round() as u32);
    paint_texture(ui.painter(), rect, texture, look::corner(rect.width() * 11.0 / 34.0), Color32::WHITE);
}

/// A picture in `rect` with its corners rounded.
pub fn paint_texture(painter: &egui::Painter, rect: Rect, texture: egui::TextureId, radius: f32, tint: Color32) {
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.add(egui::epaint::RectShape::filled(rect, radius, tint).with_texture(texture, whole));
}

/// A cover in `rect`, or `fallback` on a tinted tile where there is none.
pub fn paint_cover(ui: &Ui, look: &Look, cover: Option<&str>, rect: Rect, radius: f32, fallback: Icon) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let radius = look::corner(radius).min(rect.height() / 2.0);
    let scale = ui.ctx().pixels_per_point();
    let rect = Rect::from_min_size(pos2((rect.left() * scale).round() / scale, (rect.top() * scale).round() / scale), rect.size());
    match cover {
        Some(url) => match covers::texture(ui.ctx(), url, (rect.width() * scale).round() as u32, (rect.height() * scale).round() as u32) {
            Some(texture) => paint_texture(ui.painter(), rect, texture, radius, Color32::WHITE),
            None => {
                ui.painter().rect_filled(rect, radius, look.ink(0.07));
            }
        },
        None => {
            ui.painter().rect_filled(rect, radius, look.wash(0.22));
            icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(rect.height() * 0.45)), fallback, look.ink(0.5));
        }
    }
}

pub fn cover(ui: &mut Ui, look: &Look, cover: Option<&str>, size: f32, radius: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    paint_cover(ui, look, cover, rect, radius, Icon::Note);
    response
}

/// Text laid out as the Kotlin app sets it: half a point between the letters, `rows` lines at most, cut with an ellipsis.
pub fn laid(painter: &egui::Painter, text: &str, font: egui::FontId, colour: Color32, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let format = egui::TextFormat { font_id: font, color: colour, extra_letter_spacing: 0.4, ..Default::default() };
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
    job.wrap = egui::text::TextWrapping { max_width: width.max(1.0), max_rows: rows, ..Default::default() };
    painter.layout_job(job)
}

/// One line of text from `at`, its left edge and its middle, no wider than `width`. Answers how wide it came out.
pub fn line(painter: &egui::Painter, at: Pos2, text: &str, font: egui::FontId, colour: Color32, width: f32) -> f32 {
    let galley = laid(painter, text, font, colour, width, 1);
    let size = galley.size();
    painter.galley(at - vec2(0.0, size.y / 2.0), galley, colour);
    size.x
}
/// Which service something is from: its mark, in the service's colour (Tidal's black in the writing's colour).
pub fn badge(ui: &mut Ui, look: &Look, provider: &str, size: f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_badge(ui.painter(), look, provider, rect);
    response.on_hover_text(marks::name(provider));
}

pub fn paint_badge(painter: &egui::Painter, look: &Look, provider: &str, rect: Rect) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static MADE: OnceLock<Mutex<HashMap<&'static str, &'static icons::File>>> = OnceLock::new();
    let shape = marks::path(provider);
    // White, and tinted as it is drawn; kept for good, as there are only a handful of services.
    let file = *MADE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).entry(shape).or_insert_with(|| {
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {v} {v}" width="{v}" height="{v}"><path fill="#fff" d="{shape}"/></svg>"##, v = marks::VIEWPORT);
        Box::leak(Box::new((format!("bytes://mark-{provider}.svg"), svg.into_bytes())))
    });
    let colour = if provider == "TIDAL" { look.text } else { look::hex(marks::colour(provider), look.text) };
    icons::paint_svg(painter, rect, file, colour);
}

/// Noctorium's own playlists' badge: the mark, small.
pub fn noctorium_badge(ui: &mut Ui, size: f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_mark(ui, rect);
    response.on_hover_text("Noctorium");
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
        paint_cover(ui, look, cover.as_deref(), icon, 4.0, Icon::Queue);
    }
    let badge_room = if compact { 0.0 } else { 24.0 };
    let pin_room = if pinned { 16.0 } else { 0.0 };
    let left = icon.right() + 8.0;
    let right = rect.right() - badge_room - pin_room;
    line(ui.painter(), pos2(left, rect.center().y), title, look::regular(13.0), look.subtext, right - left);
    if pinned {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(right + 8.0, rect.center().y), Vec2::splat(12.0)), Icon::Pin, look.accent);
    }
    if !compact {
        let place = Rect::from_center_size(pos2(rect.right() - 12.0, rect.center().y), Vec2::splat(14.0));
        match provider {
            Some(p) => paint_badge(ui.painter(), look, p, place),
            None => paint_mark(ui, place),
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
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(title).font(look::bold(21.0)).color(look.text));
        if let Some(sub) = subtitle.filter(|s| !s.is_empty()) {
            ui.label(RichText::new(sub).font(look::regular(12.0)).extra_letter_spacing(0.4).color(look.subtext.gamma_multiply(0.8)));
        }
        ui.add_space(8.0);
    });
}

/// A page's name with a line under it, as `ScreenHeading`.
pub fn page_heading(ui: &mut Ui, look: &Look, title: &str, subtitle: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(RichText::new(title).font(look::bold(32.0)).color(look.text));
    ui.label(RichText::new(subtitle).font(look::regular(12.0)).color(look.subtext));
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

/// A chip: a rounded choice, lit when chosen, as Home's filter has them.
pub fn chip(ui: &mut Ui, look: &Look, text: &str, selected: bool) -> egui::Response {
    chip_with(ui, look, None, text, selected, 40.0)
}

/// A chip `height` tall with an icon before its words.
pub fn chip_with(ui: &mut Ui, look: &Look, icon: Option<Icon>, text: &str, selected: bool, height: f32) -> egui::Response {
    let font = if selected || icon.is_some() { look::semibold(13.0) } else { look::regular(13.0) };
    let measured = laid(ui.painter(), text, font.clone(), look.text, f32::INFINITY, 1).size();
    let before = if icon.is_some() { 23.0 } else { 0.0 };
    let pad = if icon.is_some() { 9.0 } else { 14.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(measured.x + before + pad * 2.0 + if icon.is_some() { 7.0 } else { 0.0 }, height), Sense::click());
    let hover = ui.ctx().animate_bool(response.id, response.hovered());
    let colour = if selected { look.accent } else if icon.is_some() { look.text } else { look.subtext };
    let (fill, edge) = if selected { (look.wash(0.28), look.accent.gamma_multiply(0.45)) } else { (look.ink(0.07 * hover), look.ink(0.24)) };
    ui.painter().rect(rect, look::radius(10.0), fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
    if let Some(icon) = icon {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + pad + 7.0, rect.center().y), Vec2::splat(16.0)), icon, look.accent);
    }
    line(ui.painter(), pos2(rect.left() + pad + before, rect.center().y), text, font, colour, f32::INFINITY);
    crate::app::labelled(&response, text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A button with round ends, as Material's: filled in `fill`, or outlined with none.
pub fn pill(ui: &mut Ui, look: &Look, icon: Option<Icon>, text: &str, fill: Option<Color32>, colour: Color32, height: f32) -> egui::Response {
    let font = look::semibold(if height < 36.0 { 12.0 } else { 14.0 });
    let words = laid(ui.painter(), text, font.clone(), colour, f32::INFINITY, 1).size().x;
    let pad = if height < 36.0 { 12.0 } else { 20.0 };
    let before = if icon.is_some() { 24.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(words + before + pad * 2.0, height), Sense::click());
    let hover = ui.ctx().animate_bool(response.id, response.hovered());
    let edge = if fill.is_some() { Stroke::NONE } else { Stroke::new(1.0_f32, look.ink(0.24)) };
    ui.painter().rect(rect, look::corner(height / 2.0).min(height / 2.0), fill.unwrap_or(Color32::TRANSPARENT), edge, egui::StrokeKind::Inside);
    ui.painter().rect_filled(rect, look::corner(height / 2.0).min(height / 2.0), look.ink(0.1 * hover));
    if let Some(icon) = icon {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + pad + 8.0, rect.center().y), Vec2::splat(17.0)), icon, colour);
    }
    line(ui.painter(), pos2(rect.left() + pad + before, rect.center().y), text, font, colour, f32::INFINITY);
    crate::app::labelled(&response, text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A filled button in the accent, for Play and the like.
pub fn primary(ui: &mut Ui, look: &Look, text: &str) -> egui::Response {
    pill(ui, look, None, text, Some(look.accent), look.on_accent, 40.0)
}

/// An outlined button beside a primary one.
pub fn secondary(ui: &mut Ui, look: &Look, text: &str) -> egui::Response {
    pill(ui, look, None, text, None, look.text, 40.0)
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
    ui.menu_button("Add to playlist", |ui| crate::bars::add_menu(ui, view, state, track));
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
    if state.queue.radio.is_some() && state.queue.tracks.iter().any(|t| t.key == track.key) && ui.button("Not for this radio").clicked() {
        view.with_track("notForRadio", track);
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
    if state.raw.get("downloads").is_some_and(|d| d["canSaveAsMp3"] == true) && ui.button("Save as MP3").clicked() {
        view.with_track("export", track);
        ui.close();
    }
    if ui.button("Copy link").clicked() {
        view.with_track("copyLink", track);
        ui.close();
    }
    if let Some(url) = Some(&track.source_url).filter(|u| u.starts_with("https://")) {
        if ui.button(format!("Open on {}", marks::name(&track.provider))).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            ui.close();
        }
    }
    if let Some(mut fields) = view.within.clone() {
        ui.separator();
        if ui.button("Take out of this playlist").clicked() {
            fields["track"] = crate::track_json(track);
            view.send("removeFromPlaylist", fields);
            ui.close();
        }
    }
}

/// The artists under a song, each name opening their page.
fn artist_line(ui: &mut Ui, view: &mut View, track: &Track, size: f32) {
    let look = view.look;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if track.artists.is_empty() {
            ui.label(RichText::new(&track.artist_line).font(look::regular(size)).color(look.subtext));
            return;
        }
        for (i, artist) in track.artists.iter().enumerate() {
            if i > 0 {
                ui.label(RichText::new(", ").font(look::regular(size)).color(look.subtext));
            }
            let name = ui.add(egui::Label::new(RichText::new(&artist.name).font(look::regular(size)).extra_letter_spacing(0.4).color(look.subtext)).sense(Sense::click()).truncate());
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
/// it was clicked to play. One off the screen only takes up its room.
pub fn track_row(ui: &mut Ui, view: &mut View, state: &State, track: &Track, number: Option<usize>) -> bool {
    let look = view.look;
    let playing = state.current().is_some_and(|c| c.key == track.key);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 64.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let hover = ui.ctx().animate_bool(response.id, ui.rect_contains_pointer(rect));
    ui.painter().rect_filled(rect, look::corner(12.0), look.card.gamma_multiply(0.55));
    ui.painter().rect_filled(rect, look::corner(12.0), if playing { look.accent.gamma_multiply(0.16) } else { look.ink(0.06 * hover) });
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(10.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing.x = 4.0;
    if let Some(n) = number {
        ui.add_sized(vec2(28.0, 48.0), egui::Label::new(RichText::new(n.to_string()).font(look::regular(13.0)).color(if playing { look.accent } else { look.subtext })));
    }
    cover(ui, &look, view.cover(track.artwork_url.as_deref()).as_deref(), 48.0, 9.0);
    ui.add_space(8.0);
    let right = 34.0 * 3.0 + 60.0 + 34.0;
    ui.allocate_ui(vec2((ui.available_width() - right).max(60.0), 48.0), |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(5.0);
            ui.add(egui::Label::new(RichText::new(&track.title).font(look::semibold(15.0)).extra_letter_spacing(0.4).color(if playing { look.accent } else { look.text })).truncate().selectable(false));
            artist_line(ui, view, track, 12.0);
        });
    });
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let menu = icon_button(ui, &look, Icon::More, 34.0, false, "More");
        egui::Popup::menu(&menu).show(|ui| track_menu(ui, view, state, track));
        download_button(ui, view, state, track, 34.0);
        like_button(ui, view, state, track, 34.0);
        if let Some(ms) = track.duration_ms {
            ui.label(RichText::new(clock(ms)).font(look::regular(12.0)).color(look.subtext));
        }
        ui.add_space(6.0);
        badge(ui, &look, &track.provider, 18.0);
    });
    crate::app::labelled(&response, &track.title);
    response.context_menu(|ui| track_menu(ui, view, state, track));
    response.clicked()
}

/// A list of `count` rows of one height, of which only those on the screen are drawn: thousands cost what a few do.
pub fn rows(ui: &mut Ui, count: usize, height: f32, mut draw: impl FnMut(&mut Ui, usize)) {
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), height * count as f32), Sense::hover());
    let clip = ui.clip_rect();
    let at = |y: f32| ((y - all.top()) / height).clamp(0.0, count as f32);
    for index in at(clip.top()).floor() as usize..at(clip.bottom()).ceil() as usize {
        let place = Rect::from_min_size(all.min + vec2(0.0, height * index as f32), vec2(all.width(), height));
        draw(&mut ui.new_child(egui::UiBuilder::new().id_salt(index).max_rect(place)), index);
    }
}

/// Keeps the song on this computer, through Noctorium: a ring while it comes, a tick once it is here.
pub fn download_button(ui: &mut Ui, view: &mut View, state: &State, track: &Track, size: f32) {
    let kept = state.downloads.entries.iter().any(|d| d.track.key == track.key);
    let job = state.downloads.active.iter().find(|j| j.track.key == track.key);
    if let Some(job) = job {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let (centre, radius) = (rect.center(), size * 0.25);
        ui.painter().circle_stroke(centre, radius, Stroke::new(2.0_f32, view.look.ink(0.2)));
        let points = (0..=24).map(|i| egui::Vec2::angled(i as f32 / 24.0 * job.progress.clamp(0.02, 1.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2) * radius).map(|v| centre + v).collect();
        ui.painter().add(egui::Shape::line(points, Stroke::new(2.0_f32, view.look.accent)));
        crate::app::labelled(&response, "Cancel the download");
        if response.on_hover_text("Downloading: click to cancel").clicked() {
            view.send("cancelDownload", json!({ "key": track.key }));
        }
        return;
    }
    let look = view.look;
    if icon_button(ui, &look, if kept { Icon::Check } else { Icon::Download }, size, kept, if kept { "Downloaded" } else { "Download" }).clicked() && !kept {
        view.with_track("download", track);
    }
}

/// How a card is drawn: how wide, whether it is a song (played by a click, so it shows a play button) and round for an artist.
#[derive(Clone, Copy)]
pub struct Card {
    pub size: f32,
    pub song: bool,
    pub round: bool,
}

/// How tall the writing under a card's cover may be: a title of two lines and one more.
const CARD_WORDS: f32 = 66.0;

/// A card for a song or a playlist: the cover, its title on two lines and the line under it, and a badge where services mix.
pub fn card(ui: &mut Ui, look: &Look, cover_url: Option<&str>, title: &str, below: &str, provider: Option<&str>, card: Card) -> egui::Response {
    let size = card.size;
    let (rect, response) = ui.allocate_exact_size(vec2(size, size + CARD_WORDS), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let art = Rect::from_min_size(rect.min, Vec2::splat(size));
    let radius = if card.round { size / 2.0 } else if card.song { 14.0 } else { 11.0 };
    let hover = ui.ctx().animate_bool(response.id, response.hovered());
    let lifted = if card.song { art.expand(size * 0.0175 * hover) } else { art };
    let radius_drawn = if card.round { radius } else { look::corner(radius) };
    let scale = ui.ctx().pixels_per_point();
    let px = (size * scale).round() as u32;
    // Always the texture of the card at rest, so that pointing at it asks for nothing.
    match cover_url {
        Some(url) => match covers::texture(ui.ctx(), url, px, px) {
            Some(texture) => paint_texture(ui.painter(), lifted, texture, radius_drawn, Color32::WHITE),
            None => {
                ui.painter().rect_filled(art, radius_drawn, look.ink(0.07));
            }
        },
        None => paint_cover(ui, look, None, art, radius, if card.round { Icon::Person } else { Icon::Queue }),
    }
    if let Some(p) = provider {
        let place = Rect::from_min_size(art.min + vec2(8.0, 8.0), Vec2::splat(24.0));
        ui.painter().circle_filled(place.center(), 12.0, look.page.gamma_multiply(0.75));
        paint_badge(ui.painter(), look, p, place.shrink(4.0));
    }
    if card.song && hover > 0.0 {
        ui.painter().rect_filled(lifted, radius_drawn, Color32::from_black_alpha((71.0 * hover) as u8));
        let play = art.right_bottom() - vec2(29.0, 29.0);
        ui.painter().circle_filled(play, 19.0, look.accent.gamma_multiply(hover));
        icons::paint(ui.painter(), Rect::from_center_size(play, Vec2::splat(24.0)), Icon::Play, look.on_accent.gamma_multiply(hover));
    }
    let words = laid(ui.painter(), title, look::semibold(if card.song { 13.0 } else { 14.0 }), look.text, size, 2);
    let at = art.left_bottom() + vec2(0.0, 9.0);
    let tall = words.size().y;
    ui.painter().galley(at, words, look.text);
    if !below.is_empty() {
        let words = laid(ui.painter(), below, look::regular(12.0), look.subtext.gamma_multiply(0.85), size, 1);
        ui.painter().galley(at + vec2(0.0, tall + 2.0), words, look.subtext);
    }
    crate::app::labelled(&response, title);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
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
    ui.horizontal(|ui| icon_button(ui, look, Icon::Back, 40.0, false, "Back").clicked()).inner
}