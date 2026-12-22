//! Now playing, in each of the Kotlin desktop's layouts (`NowPlayingLayouts.kt`): the song large, and beside it what
//! plays next or the lyrics.

use crate::app::{icon_button, labelled, Panel, View};
use crate::bars::{devices_button, icon_at, sleep_button};
use crate::icons::Icon;
use crate::look::{self, mix, Look};
use crate::seekbar::{self, gradient, Times};
use crate::widgets::{self, chip, chip_with, cover, empty, laid, line, secondary};
use crate::{clock, covers, sound, track_json};
use eframe::egui::{self, pos2, vec2, Align, Color32, Layout, Mesh, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, Vec2};
use noctorium_client::parts::Track;
use noctorium_client::State;
use serde_json::json;
use std::f32::consts::TAU;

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

const PANEL: f32 = 430.0;

pub fn now_playing(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let whole = ui.max_rect();
    let Some(track) = state.current().cloned() else {
        empty(ui, &look, "Nothing playing", "Choose a track, then click the player to open this view.");
        return;
    };
    let art = view.cover(track.artwork_url.as_deref());
    let (lead, deep) = art.as_deref().and_then(|url| covers::colours(ui.ctx(), url)).unwrap_or((look.accent, look.wash(0.35)));
    let (top, foot) = whole.split_top_bottom_at_fraction(0.5);
    let (a, b) = (mix(look.page, lead, 0.42), mix(look.page, deep, 0.3));
    gradient(ui.painter(), top, a, b, false);
    gradient(ui.painter(), foot, b, look.page, false);
    let full = Rect::from_min_max(whole.min, pos2(whole.right(), whole.bottom() - view.foot));
    let wide = full.width() >= 840.0;
    let song = Song { track, art, lead, wide };
    match state.settings.desktop.now_playing_layout.as_str() {
        "STAGE" => stage(ui, view, state, &song, full),
        "FOCUS" => focus(ui, view, state, &song, full.shrink2(vec2(28.0, 20.0)), 460.0),
        "BANNER" => banner(ui, view, state, &song, full.shrink(20.0)),
        "SING_ALONG" => sing_along(ui, view, state, &song, full.shrink(20.0)),
        "IMMERSIVE" => immersive(ui, view, state, &song, full),
        "SPLIT" => split(ui, view, state, &song, full),
        "COVER_FLOW" => cover_flow(ui, view, state, &song, full),
        "TURNTABLE" => {
            let (hero, side) = beside(view, full.shrink(20.0), song.wide, false);
            turntable(ui, view, state, &song, hero);
            panel_in(ui, view, state, &song.track, side);
        }
        "POSTER" => poster(ui, view, state, &song, full),
        "PLAYLIST" => playlist(ui, view, state, &song, full.shrink(20.0)),
        name => {
            let (hero, side) = beside(view, full.shrink(20.0), song.wide, name == "PANEL_LEFT");
            standard(ui, view, state, &song, hero);
            panel_in(ui, view, state, &song.track, side);
        }
    }
}

/// The song shown, and what is drawn from its cover.
struct Song {
    track: Track,
    art: Option<String>,
    lead: Color32,
    wide: bool,
}

/// Where the song and the panel go: side by side, or one over the other in a narrow window with the room for both.
fn beside(view: &View, full: Rect, wide: bool, left: bool) -> (Rect, Option<Rect>) {
    if !view.panel_open {
        return (full, None);
    }
    if wide {
        let width = PANEL.min(full.width() * 0.45);
        let (panel, hero) = if left {
            let (panel, hero) = full.split_left_right_at_x(full.left() + width);
            (panel, Rect::from_min_max(hero.min + vec2(20.0, 0.0), hero.max))
        } else {
            let (hero, panel) = full.split_left_right_at_x(full.right() - width);
            (panel, Rect::from_min_max(hero.min, hero.max - vec2(20.0, 0.0)))
        };
        return (hero, Some(panel));
    }
    if full.height() < 560.0 {
        return (full, None);
    }
    let (hero, panel) = full.split_top_bottom_at_fraction(0.56);
    (Rect::from_min_max(hero.min, hero.max - vec2(0.0, 14.0)), Some(panel))
}

/// A child over `rect`, laid down its left edge or its middle, kept inside it.
fn within<R>(ui: &mut Ui, rect: Rect, align: Align, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(align)));
    child.set_clip_rect(rect.expand(6.0).intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing = Vec2::ZERO;
    add(&mut child)
}

// ------------------------------------------------------------------------------------------------ The pieces

/// The title and the artists under it, each name opening their page. `rows` lines of title at most.
#[allow(clippy::too_many_arguments)]
fn heading(ui: &mut Ui, view: &mut View, track: &Track, title: f32, artist: f32, rows: usize, centred: bool) {
    let look = view.look;
    let width = ui.available_width();
    let words = laid(ui.painter(), &track.title, look::bold(title), look.text, width, rows);
    let (rect, response) = ui.allocate_exact_size(vec2(width, words.size().y), Sense::hover());
    let x = if centred { rect.center().x - words.size().x / 2.0 } else { rect.left() };
    ui.painter().galley(pos2(x, rect.top()), words, look.text);
    labelled(&response, &track.title);
    ui.add_space(artist * 0.3);
    artists(ui, view, track, artist, centred);
}

fn artists(ui: &mut Ui, view: &mut View, track: &Track, size: f32, centred: bool) {
    let quiet = view.look.ink(0.66);
    let whole = laid(ui.painter(), &track.artist_line, look::regular(size), quiet, f32::INFINITY, 1).size();
    let width = ui.available_width();
    let before = if centred { ((width - whole.x - 24.0) / 2.0).max(0.0) } else { 0.0 };
    ui.allocate_ui_with_layout(vec2(width, whole.y + 2.0), Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(before);
        for (i, artist) in track.artists.iter().enumerate() {
            let write = |text: &str| RichText::new(text).font(look::regular(size)).extra_letter_spacing(0.4).color(quiet);
            if i > 0 {
                ui.label(write(", "));
            }
            let name = ui.add(egui::Label::new(write(&artist.name)).sense(Sense::click()).truncate());
            if name.hovered() {
                ui.painter().hline(name.rect.x_range(), name.rect.bottom() - 1.0, Stroke::new(1.0_f32, quiet));
            }
            if name.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                view.open_artist(track, &artist.name);
            }
        }
        if track.artists.is_empty() {
            ui.label(RichText::new(&track.artist_line).font(look::regular(size)).color(quiet));
        }
        ui.add_space(8.0);
        let look = view.look;
        widgets::badge(ui, &look, &track.provider, (size * 1.1).min(20.0));
    });
}

/// How wide the bare transport is.
const TRANSPORT: f32 = 44.0 * 2.0 + 56.0;

/// Previous, play and next, bare and large.
fn transport(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let playing = state.playback.status == "playing";
    let button = |ui: &mut Ui, icon: Icon, size: f32, inner: f32, name: &str| {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let hover = ui.ctx().animate_bool(response.id, response.hovered());
        ui.painter().circle_filled(rect.center(), size / 2.0, look.ink(0.1 * hover));
        icon_at(ui, rect, inner, icon, look.text);
        labelled(&response, name);
        response.on_hover_text(name)
    };
    if button(ui, Icon::Previous, 44.0, 28.0, "Previous track").clicked() {
        view.send("previous", json!({}));
    }
    if state.playback.status == "resolving" {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
        egui::Spinner::new().size(28.0).color(look.text).paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(28.0)));
    } else if button(ui, if playing { Icon::Pause } else { Icon::Play }, 56.0, 42.0, if playing { "Pause" } else { "Play" }).clicked() {
        view.send("toggle", json!({}));
    }
    if button(ui, Icon::Next, 44.0, 28.0, "Next track").clicked() {
        view.send("next", json!({}));
    }
}

/// The transport with the seek bar after it, on one row.
fn controls(ui: &mut Ui, view: &mut View, state: &State) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(vec2(width, 56.0), Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        transport(ui, view, state);
        ui.add_space(16.0);
        seekbar::seek_bar(ui, view, state, (width - TRANSPORT - 16.0).max(60.0), Times::Ends);
    });
}

/// The song's actions, the line sung or its album, and where it plays.
fn footer(ui: &mut Ui, view: &mut View, state: &State, track: &Track) {
    let look = view.look;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    let side = |ui: &mut Ui, rect: Rect, add: &mut dyn FnMut(&mut Ui)| {
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
        child.spacing_mut().item_spacing = Vec2::ZERO;
        add(&mut child);
    };
    let left = 34.0 * 4.0;
    side(ui, Rect::from_min_size(rect.min, vec2(left, 34.0)), &mut |ui| {
        widgets::like_button(ui, view, state, track, 34.0);
        widgets::download_button(ui, view, state, track, 34.0);
        if icon_button(ui, &look, Icon::Link, 34.0, false, "Copy link").clicked() {
            view.with_track("copyLink", track);
        }
        if icon_button(ui, &look, Icon::Insights, 34.0, view.sound_shown, "Visualiser").clicked() {
            view.sound_shown = !view.sound_shown;
        }
    });
    let right = 34.0 * 4.0;
    side(ui, Rect::from_min_max(pos2(rect.right() - right, rect.top()), rect.max), &mut |ui| {
        sleep_button(ui, view, state, 34.0);
        devices_button(ui, view, state, 34.0);
        if icon_button(ui, &look, Icon::Panel, 34.0, view.panel_open, "Up next and lyrics").clicked() {
            view.panel_open = !view.panel_open;
        }
        let tune = icon_button(ui, &look, Icon::Tune, 34.0, false, "Layout");
        egui::Popup::menu(&tune).show(|ui| {
            for (name, title) in LAYOUTS {
                if ui.selectable_label(layout_is(state, name), title).clicked() {
                    view.send("nowPlayingLayout", json!({ "name": name }));
                    ui.close();
                }
            }
        });
    });
    let sung = sung_line(state, track);
    let text = match (&state.connect.target, sung, &track.album) {
        (Some(device), ..) => format!("Playing on {}", device.name),
        (_, Some(line), _) => line,
        (_, _, Some(album)) => album.title.clone(),
        _ => state.playback.format.clone().unwrap_or_default(),
    };
    let room = width - left - right - 16.0;
    if room > 60.0 {
        let words = laid(ui.painter(), &text, look::regular(12.0), look.ink(0.6), room, 1);
        ui.painter().galley(pos2(rect.left() + left + 8.0 + (room - words.size().x) / 2.0, rect.center().y - words.size().y / 2.0), words, look.text);
    }
}

fn layout_is(state: &State, name: &str) -> bool {
    let layout = state.settings.desktop.now_playing_layout.as_str();
    layout == name || (layout.is_empty() && name == "SIDE_BY_SIDE")
}

/// The line being sung, where the lyrics here are this song's and timed.
fn sung_line(state: &State, track: &Track) -> Option<String> {
    let source = state.lyrics.shown().filter(|s| s.synced && crate::lyrics_are_for(state.lyrics.track_key.as_deref(), track))?;
    let starts: Vec<Option<u64>> = source.lines.iter().map(|l| l.start_ms).collect();
    line_now(&starts, state.position_ms()).map(|i| source.lines[i].text.trim().to_string()).filter(|t| !t.is_empty())
}

/// The cover `side` square at the middle of the column, or the visualiser in its place.
fn picture(ui: &mut Ui, view: &mut View, state: &State, song: &Song, side: f32) {
    let look = view.look;
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let radius = look::corner(20.0).min(side / 2.0);
    if view.sound_shown {
        ui.painter().rect_filled(rect, radius, look.ink(0.055));
        sound::visualiser(ui, view, state, rect.shrink(side * 0.06));
    } else {
        let shadow = egui::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(90) };
        ui.painter().add(shadow.as_shape(rect, radius));
        widgets::paint_cover(ui, &look, song.art.as_deref(), rect, 20.0, Icon::Note);
    }
}

// ------------------------------------------------------------------------------------------------ The layouts

/// The song on the left: its name, the controls and the cover down the middle.
fn standard(ui: &mut Ui, view: &mut View, state: &State, song: &Song, rect: Rect) {
    let rest = 34.0 + 22.0 + 66.0 + 18.0 + 14.0 + 34.0;
    let side = (rect.height() - rest).min(rect.width() * 0.82).clamp(80.0, 430.0);
    let width = rect.width().min(620.0);
    let block = Rect::from_center_size(rect.center(), vec2(width, (side + rest).min(rect.height())));
    within(ui, block, Align::Center, |ui| {
        heading(ui, view, &song.track, 26.0, 14.0, 1, true);
        ui.add_space(8.0);
        controls(ui, view, state);
        ui.add_space(14.0);
        picture(ui, view, state, song, side);
        ui.add_space(12.0);
        footer(ui, view, state, &song.track);
    });
}

/// The cover, the song and the controls stacked down the middle.
fn focus(ui: &mut Ui, view: &mut View, state: &State, song: &Song, rect: Rect, most: f32) {
    let rest = 38.0 + 24.0 + 30.0 + 56.0 + 34.0 + 36.0;
    let side = (rect.height() - rest).min(rect.width()).clamp(80.0, most);
    let block = Rect::from_center_size(rect.center(), vec2(rect.width().min(560.0), (side + rest).min(rect.height())));
    within(ui, block, Align::Center, |ui| {
        picture(ui, view, state, song, side);
        ui.add_space(20.0);
        heading(ui, view, &song.track, 28.0, 15.0, 1, true);
        ui.add_space(8.0);
        let width = ui.available_width();
        seekbar::seek_bar(ui, view, state, width, Times::Ends);
        ui.allocate_ui_with_layout(vec2(TRANSPORT, 56.0), Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            transport(ui, view, state);
        });
        footer(ui, view, state, &song.track);
    });
}

/// A large cover with the song and its controls beside it, and nothing else.
fn stage(ui: &mut Ui, view: &mut View, state: &State, song: &Song, full: Rect) {
    if !song.wide {
        return focus(ui, view, state, song, full.shrink2(vec2(28.0, 20.0)), 560.0);
    }
    let area = full.shrink(36.0);
    let side = area.height().min(area.width() * 0.5).min(560.0);
    let words = (area.width() - side - 48.0).min(560.0);
    let left = area.center().x - (side + 48.0 + words) / 2.0;
    within(ui, Rect::from_min_size(pos2(left, area.center().y - side / 2.0), Vec2::splat(side)), Align::Min, |ui| picture(ui, view, state, song, side));
    let column = Rect::from_center_size(pos2(left + side + 48.0 + words / 2.0, area.center().y), vec2(words, 220.0_f32.min(area.height())));
    within(ui, column, Align::Min, |ui| {
        heading(ui, view, &song.track, 32.0, 16.0, 2, false);
        ui.add_space(14.0);
        controls(ui, view, state);
        ui.add_space(6.0);
        footer(ui, view, state, &song.track);
    });
}

/// The song in one band across the top, the panel the full width beneath.
fn banner(ui: &mut Ui, view: &mut View, state: &State, song: &Song, rect: Rect) {
    let side = 176.0_f32.min(rect.height() * 0.4).min(rect.width() * 0.36);
    let (band, below) = rect.split_top_bottom_at_y(rect.top() + side);
    within(ui, Rect::from_min_size(band.min, Vec2::splat(side)), Align::Min, |ui| picture(ui, view, state, song, side));
    let words = Rect::from_min_max(pos2(band.left() + side + 24.0, band.center().y - 75.0_f32.min(side / 2.0)), band.max);
    within(ui, words, Align::Min, |ui| {
        heading(ui, view, &song.track, 26.0, 14.0, 1, false);
        ui.add_space(6.0);
        controls(ui, view, state);
        footer(ui, view, state, &song.track);
    });
    let below = Rect::from_min_max(below.min + vec2(0.0, 18.0), below.max);
    panel_in(ui, view, state, &song.track, (view.panel_open && below.height() > 140.0).then_some(below));
}

/// The lyrics large across most of the screen, the cover and the controls in a column beside them.
fn sing_along(ui: &mut Ui, view: &mut View, state: &State, song: &Song, rect: Rect) {
    if !song.wide {
        return standard(ui, view, state, song, rect);
    }
    let (column, words) = rect.split_left_right_at_x(rect.left() + 380.0_f32.min(rect.width() * 0.4));
    focus(ui, view, state, song, column, 330.0);
    ask_for_lyrics(view, state, &song.track);
    within(ui, Rect::from_min_max(words.min + vec2(36.0, 0.0), words.max), Align::Min, |ui| lyrics(ui, view, state, &song.track, 30.0));
}

/// A cover over all of `rect`, cut to it.
fn fill_cover(ui: &Ui, view: &View, song: &Song, rect: Rect) {
    ui.painter().rect_filled(rect, 0.0, view.look.wash(0.2));
    let longer = rect.width().max(rect.height());
    // In steps, so that dragging the window's edge does not make a cover for every size on the way.
    let px = ((longer * ui.ctx().pixels_per_point() / 256.0).ceil() as u32 * 256).min(1536);
    let Some(texture) = song.art.as_deref().and_then(|url| covers::texture(ui.ctx(), url, px, px)) else { return };
    let cut = vec2(rect.width() / longer, rect.height() / longer) / 2.0;
    let uv = Rect::from_min_max(pos2(0.5 - cut.x, 0.5 - cut.y), pos2(0.5 + cut.x, 0.5 + cut.y));
    ui.painter().image(texture, rect, uv, Color32::WHITE);
}

/// The cover fills the screen, the song and the controls over its foot.
fn immersive(ui: &mut Ui, view: &mut View, state: &State, song: &Song, full: Rect) {
    let look = view.look;
    fill_cover(ui, view, song, full);
    if view.sound_shown {
        let (_, foot) = full.split_top_bottom_at_fraction(0.35);
        sound::visualiser(ui, view, state, foot);
    }
    let stops = [(0.0, 0.22), (0.12, 0.0), (0.55, 0.0), (0.78, 0.74), (1.0, 0.95)];
    for pair in stops.windows(2) {
        let y = |s: f32| full.top() + full.height() * s;
        let strip = Rect::from_min_max(pos2(full.left(), y(pair[0].0)), pos2(full.right(), y(pair[1].0)));
        gradient(ui.painter(), strip, look.page.gamma_multiply(pair[0].1), look.page.gamma_multiply(pair[1].1), false);
    }
    let (across, up) = if full.width() >= 900.0 { (44.0, 30.0) } else { (24.0, 16.0) };
    let title = (full.width() / 21.0).clamp(30.0, 76.0);
    let artist = (title * 0.36).clamp(15.0, 27.0);
    let width = (full.width() - across * 2.0).min(900.0);
    let tall = laid(ui.painter(), &song.track.title, look::bold(title), look.text, width, 2).size().y;
    let height = tall + artist * 1.8 + 20.0 + 56.0 + 4.0 + 34.0;
    within(ui, Rect::from_min_size(pos2(full.left() + across, full.bottom() - up - height), vec2(width, height)), Align::Min, |ui| {
        heading(ui, view, &song.track, title, artist, 2, false);
        ui.add_space(16.0);
        controls(ui, view, state);
        ui.add_space(4.0);
        footer(ui, view, state, &song.track);
    });
}

/// The cover fills the left half, the song and the panel share the right.
fn split(ui: &mut Ui, view: &mut View, state: &State, song: &Song, full: Rect) {
    let (art, rest) = if song.wide {
        let right = (full.width() / 2.0).max(PANEL + 56.0).min(full.width() * 0.62);
        full.split_left_right_at_x(full.right() - right)
    } else {
        full.split_top_bottom_at_fraction(0.34)
    };
    if view.sound_shown {
        sound::visualiser(ui, view, state, art.shrink(20.0));
    } else {
        fill_cover(ui, view, song, art);
    }
    let inner = rest.shrink2(vec2(28.0, 22.0));
    let shows = view.panel_open && inner.height() > 380.0;
    let words = laid(ui.painter(), &song.track.title, look::bold(28.0), view.look.text, inner.width(), 2).size().y + 27.0 + 8.0 + 56.0 + 44.0;
    let top = if shows { inner.top() } else { inner.center().y - words / 2.0 };
    within(ui, Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), words)), Align::Min, |ui| {
        heading(ui, view, &song.track, 28.0, 15.0, 2, false);
        ui.add_space(8.0);
        controls(ui, view, state);
        footer(ui, view, state, &song.track);
    });
    panel_in(ui, view, state, &song.track, shows.then(|| Rect::from_min_max(pos2(inner.left(), inner.top() + words + 12.0), inner.max)));
}

/// A picture on four corners, in strips so that it leans smoothly. `shade` darkens it towards the page.
fn leaning(ui: &Ui, texture: egui::TextureId, corners: [Pos2; 4], v: [f32; 2], tints: [Color32; 2]) {
    let [tl, tr, br, bl] = corners;
    let mut mesh = Mesh::with_texture(texture);
    const STRIPS: u32 = 12;
    for i in 0..=STRIPS {
        let t = i as f32 / STRIPS as f32;
        for (at, v, tint) in [(tl.lerp(tr, t), v[0], tints[0]), (bl.lerp(br, t), v[1], tints[1])] {
            mesh.vertices.push(egui::epaint::Vertex { pos: at, uv: pos2(t, v), color: tint });
        }
        if i > 0 {
            let n = i * 2;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// The queue as a row of covers turned towards the one playing; a click on another plays it.
fn cover_flow(ui: &mut Ui, view: &mut View, state: &State, song: &Song, full: Rect) {
    const REACH: f32 = 4.0;
    let look = view.look;
    let queue = &state.queue;
    let position = ui.ctx().animate_value_with_time(ui.id().with("flow"), queue.current_index.max(0) as f32, if state.settings.animations { 0.52 } else { 0.0 });
    let words = 34.0 + 24.0 + 40.0 + 56.0 + 34.0;
    let side = ((full.height() - words - 40.0) / 1.42).min(full.width() * 0.34).clamp(80.0, 470.0);
    let top = full.top() + ((full.height() - words - side * 1.42 - 20.0) / 2.0).max(8.0) + side * 0.06;
    let mut order: Vec<usize> = (0..queue.tracks.len()).filter(|i| (*i as f32 - position).abs() < REACH + 1.0).collect();
    // The furthest first, so that the nearer lie over them.
    order.sort_by(|a, b| (*b as f32 - position).abs().total_cmp(&(*a as f32 - position).abs()));
    let px = (side * ui.ctx().pixels_per_point()).round() as u32;
    let mut places = Vec::new();
    for index in order {
        let offset = index as f32 - position;
        let (distance, direction) = (offset.abs(), offset.signum());
        let (turned, beyond) = (distance.min(1.0), (distance - 1.0).max(0.0));
        let scale = 1.0 - 0.14 * turned - 0.05 * beyond;
        let centre = pos2(full.center().x + direction * (turned * side * 0.64 + beyond * side * 0.25) * if distance == 0.0 { 0.0 } else { 1.0 }, top + side / 2.0);
        // Turned about its middle by up to 62 degrees, seen from a little way off: the near edge stands taller.
        let turn = (62.0 * turned).to_radians();
        let (half, depth) = (side * scale / 2.0, 0.16 * turn.sin());
        let across = half * turn.cos().max(0.2);
        let (left_tall, right_tall) = if direction > 0.0 { (half * (1.0 - depth), half * (1.0 + depth)) } else { (half * (1.0 + depth), half * (1.0 - depth)) };
        let corners = [centre + vec2(-across, -left_tall), centre + vec2(across, -right_tall), centre + vec2(across, right_tall), centre + vec2(-across, left_tall)];
        let art = view.cover(queue.tracks[index].artwork_url.as_deref());
        let alpha = (REACH + 1.0 - distance).clamp(0.0, 1.0);
        let shade = 1.0 - (0.2 * turned + 0.13 * beyond).min(0.75);
        let back = Shape::convex_polygon(corners.to_vec(), look.page.gamma_multiply(alpha), Stroke::NONE);
        ui.painter().add(back);
        match art.and_then(|url| covers::texture(ui.ctx(), &url, px, px)) {
            Some(texture) => {
                let tint = Color32::WHITE.gamma_multiply(shade * alpha);
                leaning(ui, texture, corners, [0.0, 1.0], [tint; 2]);
                let fall = |p: Pos2, tall: f32| p + vec2(0.0, tall * 0.6);
                let gap = vec2(0.0, side * 0.015);
                let foot = [corners[3] + gap, corners[2] + gap, fall(corners[2], right_tall) + gap, fall(corners[3], left_tall) + gap];
                leaning(ui, texture, foot, [1.0, 0.7], [tint.gamma_multiply(0.36), Color32::TRANSPARENT]);
            }
            None => {
                ui.painter().add(Shape::convex_polygon(corners.to_vec(), look.wash(0.22).gamma_multiply(alpha), Stroke::NONE));
            }
        }
        places.push((index, Rect::from_points(&corners)));
    }
    // The nearest first, as they lie.
    let row = Rect::from_min_size(pos2(full.left(), top - side * 0.06), vec2(full.width(), side * 1.1));
    let response = ui.interact(row, ui.id().with("flow-row"), Sense::click());
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.clicked()) {
        if let Some((index, _)) = places.iter().rev().find(|(_, r)| r.contains(at)).filter(|(i, _)| *i as i32 != queue.current_index) {
            view.send("jump", json!({ "index": index }));
        }
    }
    let block = Rect::from_min_size(pos2(full.center().x - full.width().min(640.0) / 2.0 + 28.0, top + side * 1.36), vec2(full.width().min(640.0) - 56.0, words));
    within(ui, block, Align::Center, |ui| {
        heading(ui, view, &song.track, 24.0, 14.0, 1, true);
        ui.add_space(8.0);
        let width = ui.available_width();
        seekbar::seek_bar(ui, view, state, width, Times::Ends);
        ui.allocate_ui_with_layout(vec2(TRANSPORT, 56.0), Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            transport(ui, view, state);
        });
        footer(ui, view, state, &song.track);
    });
}

/// The record on a turntable, turning at 33⅓ while the music plays, its arm crossing it as the song goes.
fn turntable(ui: &mut Ui, view: &mut View, state: &State, song: &Song, rect: Rect) {
    const ASPECT: f32 = 1.42;
    let look = view.look;
    let words = 30.0 + 22.0 + 62.0 + 34.0 + 26.0;
    let width = rect.width().min((rect.height() - words) * ASPECT).clamp(160.0, 860.0);
    let deck = Rect::from_min_size(pos2(rect.center().x - width / 2.0, rect.top() + ((rect.height() - words - width / ASPECT) / 2.0).max(0.0)), vec2(width, width / ASPECT));
    let p = ui.painter().clone();
    let radius = look::corner(20.0);
    p.add(egui::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(100) }.as_shape(deck, radius));
    p.rect(deck, radius, mix(look.card, look.text, 0.05), Stroke::new(1.0_f32, look.ink(0.12)), egui::StrokeKind::Inside);
    let middle = pos2(deck.left() + deck.height() * 0.52, deck.center().y);
    let disc = deck.height() * 0.44;
    p.circle_filled(middle, disc * 1.05, mix(look.card, Color32::BLACK, 0.35));
    p.circle_filled(middle, disc, Color32::from_rgb(0x12, 0x11, 0x14));
    for i in 0..9 {
        p.circle_stroke(middle, disc * (0.42 + 0.062 * i as f32), Stroke::new(1.0_f32, Color32::from_white_alpha(if i % 3 == 0 { 26 } else { 13 })));
    }
    // The turn is kept between frames, so that a pause holds the record where it is.
    let playing = state.playback.status == "playing" && state.settings.animations;
    let id = ui.id().with("record");
    let mut turn = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    if playing {
        turn = (turn + ui.input(|i| i.stable_dt).min(0.1) * TAU / 1.8) % TAU;
        ui.data_mut(|d| d.insert_temp(id, turn));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
    let label = disc * 0.36;
    let px = (label * 2.0 * ui.ctx().pixels_per_point()).round() as u32;
    match song.art.as_deref().and_then(|url| covers::texture(ui.ctx(), url, px, px)) {
        Some(texture) => {
            let mut mesh = Mesh::with_texture(texture);
            mesh.vertices.push(egui::epaint::Vertex { pos: middle, uv: pos2(0.5, 0.5), color: Color32::WHITE });
            for i in 0..=64u32 {
                let a = i as f32 / 64.0 * TAU;
                mesh.vertices.push(egui::epaint::Vertex { pos: middle + Vec2::angled(a + turn) * label, uv: pos2(0.5, 0.5) + Vec2::angled(a) * 0.5, color: Color32::WHITE });
                if i > 0 {
                    mesh.add_triangle(0, i, i + 1);
                }
            }
            p.add(Shape::mesh(mesh));
        }
        None => {
            p.circle_filled(middle, label, song.lead);
        }
    }
    p.circle_filled(middle, disc * 0.03, look.card);
    // The arm: at rest beside the record until a song is loaded, then from its rim to its label.
    let loaded = seekbar::duration(state) > 0 && matches!(state.playback.status.as_str(), "playing" | "paused");
    let pivot = pos2(deck.right() - deck.width() * 0.1, deck.top() + deck.height() * 0.16);
    let length = deck.height() * 0.74;
    let towards = |reach: f32| {
        // Where a circle of `reach` about the record's middle meets the arm's own, on the near side.
        let between = middle - pivot;
        let d = between.length();
        let bend = ((length * length + d * d - reach * reach) / (2.0 * length * d)).clamp(-1.0, 1.0).acos();
        between.angle() - bend
    };
    let wanted = if loaded { towards(disc * (0.95 - 0.53 * seekbar::fraction(view, state))) } else { towards(disc * 1.16) };
    let angle = ui.ctx().animate_value_with_time(id.with("arm"), wanted, if state.settings.animations { 0.6 } else { 0.0 });
    let tip = pivot + Vec2::angled(angle) * length;
    p.line_segment([pivot + vec2(0.0, 4.0), tip + vec2(0.0, 4.0)], Stroke::new(5.0_f32, Color32::from_black_alpha(70)));
    p.line_segment([pivot, tip], Stroke::new(4.0_f32, Color32::from_gray(0xc4)));
    p.circle(pivot, deck.height() * 0.055, mix(look.card, look.text, 0.2), Stroke::new(1.0_f32, look.ink(0.2)));
    p.line_segment([pivot + Vec2::angled(angle) * (length * 0.93), tip], Stroke::new(11.0_f32, Color32::from_gray(0x8a)));
    if view.sound_shown {
        sound::visualiser(ui, view, state, Rect::from_min_max(pos2(middle.x + disc * 1.12, deck.bottom() - deck.height() * 0.24), deck.max - Vec2::splat(deck.height() * 0.06)));
    }
    let width = rect.width().min(660.0);
    within(ui, Rect::from_min_size(pos2(rect.center().x - width / 2.0, deck.bottom() + 16.0), vec2(width, words)), Align::Center, |ui| {
        heading(ui, view, &song.track, 22.0, 14.0, 1, true);
        ui.add_space(6.0);
        controls(ui, view, state);
        footer(ui, view, state, &song.track);
    });
}

/// No cover, only the words: the title as large as it goes in three lines, coloured from the accent to the cover's.
fn poster(ui: &mut Ui, view: &mut View, state: &State, song: &Song, full: Rect) {
    let look = view.look;
    let area = full.shrink2(vec2(if full.width() >= 900.0 { 56.0 } else { 26.0 }, 26.0));
    let foot = 56.0 + 34.0 + 12.0;
    let room = (area.height() - foot - 104.0).max(56.0);
    let set = |ui: &Ui, size: f32| {
        let format = egui::TextFormat { font_id: look::bold(size), color: Color32::WHITE, extra_letter_spacing: -0.035 * size, line_height: Some(size * 1.02), ..Default::default() };
        let mut job = egui::text::LayoutJob::single_section(song.track.title.clone(), format);
        job.wrap = egui::text::TextWrapping { max_width: area.width(), max_rows: 3, break_anywhere: false, ..Default::default() };
        ui.painter().layout_job(job)
    };
    // The largest of a ladder of sizes that fits: in steps, so that each size's letters are made once.
    let mut size = 220.0_f32;
    let mut title = set(ui, size);
    while size > 28.0 && (title.elided || title.size().y > room || title.size().x > area.width() + 1.0) {
        size = (size * 0.86).floor();
        title = set(ui, size);
    }
    let artist = (size * 0.3).clamp(17.0, 44.0);
    let album = song.track.album.as_ref().map(|a| a.title.clone()).filter(|a| !a.is_empty() && *a != song.track.title);
    // Clear of the last line's descenders, which reach under its height.
    let gap = 10.0 + size * 0.14;
    let words = title.size().y + gap + artist * 1.5 + if album.is_some() { 24.0 } else { 0.0 };
    let top = area.bottom() - foot - words;
    if view.sound_shown && top - area.top() > 60.0 {
        sound::visualiser(ui, view, state, Rect::from_min_max(area.min, pos2(area.right(), top - 20.0)));
    }
    // The letters' own colours, each by how far along the title it stands.
    let (from, to) = (mix(look.accent, look.text, 0.12), mix(song.lead, look.text, 0.3));
    let mut shape = egui::epaint::TextShape::new(pos2(area.left(), top), title.clone(), look.text);
    let mut painted = (*title).clone();
    let whole = title.size();
    for row in &mut painted.rows {
        let offset = row.pos;
        let row = std::sync::Arc::make_mut(&mut row.row);
        for vertex in &mut row.visuals.mesh.vertices {
            let along = ((vertex.pos.x + offset.x) / whole.x.max(1.0) + (vertex.pos.y + offset.y) / whole.y.max(1.0)) / 2.0;
            vertex.color = mix(from, to, along.clamp(0.0, 1.0));
        }
    }
    shape.galley = std::sync::Arc::new(painted);
    ui.painter().add(shape);
    let below = Rect::from_min_max(pos2(area.left(), top + title.size().y + gap), area.max);
    within(ui, below, Align::Min, |ui| {
        artists(ui, view, &song.track, artist, false);
        if let Some(album) = album {
            ui.add_space(6.0);
            ui.label(RichText::new(album.to_uppercase()).font(look::regular(12.0)).extra_letter_spacing(1.6).color(look.ink(0.6)));
        }
    });
    within(ui, Rect::from_min_max(pos2(area.left(), area.bottom() - foot + 12.0), area.max), Align::Min, |ui| {
        controls(ui, view, state);
        footer(ui, view, state, &song.track);
    });
}

/// The queue as a player's playlist: numbered lines with their lengths, the song and its controls over it.
fn playlist(ui: &mut Ui, view: &mut View, state: &State, song: &Song, rect: Rect) {
    let look = view.look;
    let (head, list) = rect.split_top_bottom_at_y(rect.top() + 156.0);
    within(ui, Rect::from_min_size(head.min, Vec2::splat(140.0)), Align::Min, |ui| picture(ui, view, state, song, 140.0));
    within(ui, Rect::from_min_max(head.min + vec2(160.0, 0.0), head.max), Align::Min, |ui| {
        heading(ui, view, &song.track, 20.0, 13.0, 1, false);
        controls(ui, view, state);
        footer(ui, view, state, &song.track);
    });
    ui.painter().rect(list, look::corner(12.0), look.ink(0.055), Stroke::new(1.0_f32, look.ink(0.08)), egui::StrokeKind::Inside);
    within(ui, list.shrink(8.0), Align::Min, |ui| {
        let now = usize::try_from(state.queue.current_index).ok();
        egui::ScrollArea::vertical().id_salt("playlist").auto_shrink([false, false]).show_rows(ui, 28.0, state.queue.tracks.len(), |ui, shown| {
            for index in shown {
                let track = &state.queue.tracks[index];
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                let playing = now == Some(index);
                if playing || response.hovered() {
                    ui.painter().rect_filled(rect, look::corner(6.0), if playing { look.accent.gamma_multiply(0.2) } else { look.ink(0.06) });
                }
                let colour = if playing { look.accent } else { look.text };
                let length = track.duration_ms.map(clock).unwrap_or_default();
                let name = format!("{}. {} — {}", index + 1, track.title, track.artist_line);
                line(ui.painter(), rect.left_center() + vec2(10.0, 0.0), &name, look::regular(13.0), colour, rect.width() - 80.0);
                ui.painter().text(rect.right_center() - vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, length, look::regular(12.0), look.ink(0.62));
                labelled(&response, &track.title);
                response.context_menu(|ui| widgets::track_menu(ui, view, state, track));
                if response.clicked() {
                    view.send("jump", json!({ "index": index }));
                }
            }
        });
    });
}

// -------------------------------------------------------------------------------------------------- The panel

fn panel_in(ui: &mut Ui, view: &mut View, state: &State, track: &Track, rect: Option<Rect>) {
    let Some(rect) = rect else { return };
    let look = view.look;
    ui.painter().rect(rect, look::corner(22.0), look.ink(0.055), Stroke::new(1.0_f32, look.ink(0.08)), egui::StrokeKind::Inside);
    within(ui, rect.shrink(16.0), Align::Min, |ui| panel(ui, view, state, track));
}

/// Up next or the lyrics, under their two tabs; also what the bar's buttons open beside the other pages.
pub fn panel(ui: &mut Ui, view: &mut View, state: &State, track: &Track) {
    let look = view.look;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        for (tab, name) in [(Panel::UpNext, "Up next"), (Panel::Lyrics, "Lyrics")] {
            let on = view.panel == tab;
            let words = laid(ui.painter(), name, look::semibold(15.0), look.text, f32::INFINITY, 1);
            let (rect, response) = ui.allocate_exact_size(words.size() + vec2(4.0, 12.0), Sense::click());
            let lit = ui.ctx().animate_bool(response.id, on || response.hovered());
            ui.painter().galley_with_override_text_color(rect.min + vec2(2.0, 4.0), words, look.ink(0.55 + 0.45 * lit));
            if on {
                ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - 3.0), rect.max), 1.5, look.accent);
            }
            labelled(&response, name);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                view.panel = tab;
            }
        }
    });
    ui.add_space(12.0);
    match view.panel {
        Panel::UpNext => up_next(ui, view, state),
        Panel::Lyrics => {
            ask_for_lyrics(view, state, track);
            lyrics(ui, view, state, track, 18.0);
        }
    }
}

/// The lyrics follow the song, asked for once each.
fn ask_for_lyrics(view: &mut View, state: &State, track: &Track) {
    if view.lyrics_asked.as_deref() != Some(&track.key) && !crate::lyrics_are_for(state.lyrics.track_key.as_deref(), track) {
        view.lyrics_asked = Some(track.key.clone());
        view.with_track("lyrics", track);
    }
}

/// What plays after this song, as `UpNextPanel`: a click jumps there.
fn up_next(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let queue = &state.queue;
    let current = usize::try_from(queue.current_index).ok();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("Queue").font(look::bold(15.0)).color(look.text));
        if let Some(now) = current {
            ui.label(RichText::new(format!("{} of {}", now + 1, queue.tracks.len())).font(look::regular(12.0)).color(look.ink(0.6)));
        }
    });
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        if chip_with(ui, &look, Some(Icon::Shuffle), "Shuffle", queue.shuffle, 30.0).clicked() {
            view.send("shuffle", json!({}));
        }
        let autoplay = state.raw.get("settings").and_then(|s| s["autoplay"].as_bool()).unwrap_or(false);
        if chip_with(ui, &look, Some(Icon::Infinity), "Autoplay", autoplay, 30.0).clicked() {
            view.send("autoplay", json!({ "on": !autoplay }));
        }
        if chip_with(ui, &look, Some(Icon::Delete), "Clear", false, 30.0).clicked() {
            view.send("clearUpcoming", json!({}));
        }
    });
    ui.add_space(10.0);
    let after: Vec<usize> = (current.map_or(0, |c| c + 1)..queue.tracks.len()).collect();
    egui::ScrollArea::vertical().id_salt("up-next").auto_shrink([false, false]).show(ui, |ui| {
        if after.is_empty() && queue.suggestions.is_empty() {
            ui.label(RichText::new("Nothing after this song.").color(look.subtext));
        }
        for index in after {
            let track = &queue.tracks[index];
            let row = small_row(ui, view, track);
            row.context_menu(|ui| widgets::track_menu(ui, view, state, track));
            if row.clicked() {
                view.send("jump", json!({ "index": index }));
            }
        }
        if !queue.suggestions.is_empty() {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let from = queue.suggestions_from.as_ref().map_or("Autoplay".into(), |f| format!("Autoplay · from {f}"));
                ui.label(RichText::new(from).font(look::semibold(13.0)).color(look.ink(0.66)));
                if icon_button(ui, &look, Icon::Refresh, 28.0, false, "Other songs").clicked() {
                    view.send("refreshSuggestions", json!({}));
                }
            });
            ui.add_space(6.0);
            for (i, track) in queue.suggestions.iter().enumerate() {
                let row = small_row(ui, view, track);
                row.context_menu(|ui| widgets::track_menu(ui, view, state, track));
                if row.clicked() {
                    // Only the first can be played as a suggestion; any other is played as a song picked here.
                    if i == 0 {
                        view.send("playSuggestion", json!({}));
                    } else {
                        view.play(track, std::slice::from_ref(track), "queue");
                    }
                }
            }
        }
    });
}

/// A song in a narrow list: its cover, title and artists. One off the screen only takes up its room.
pub fn small_row(ui: &mut Ui, view: &mut View, track: &Track) -> egui::Response {
    let look = view.look;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hover = ui.ctx().animate_bool(response.id, response.hovered());
    ui.painter().rect_filled(rect, look::corner(10.0), look.ink(0.07 * hover));
    let art = Rect::from_min_size(rect.min + vec2(8.0, 6.0), Vec2::splat(40.0));
    let url = view.cover(track.artwork_url.as_deref());
    widgets::paint_cover(ui, &look, url.as_deref(), art, 7.0, Icon::Note);
    let left = art.right() + 12.0;
    let length = track.duration_ms.map(clock).unwrap_or_default();
    let time = if length.is_empty() { 0.0 } else { 44.0 };
    line(ui.painter(), pos2(left, rect.center().y - 9.0), &track.title, look::semibold(13.0), look.text, rect.right() - left - time - 8.0);
    line(ui.painter(), pos2(left, rect.center().y + 9.0), &track.artist_line, look::regular(11.0), look.ink(0.62), rect.right() - left - time - 8.0);
    if time > 0.0 {
        ui.painter().text(rect.right_center() - vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, length, look::regular(11.0), look.ink(0.55));
    }
    labelled(&response, &track.title);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The line sung now: the last whose start has passed.
pub fn line_now(starts: &[Option<u64>], position: u64) -> Option<usize> {
    starts.iter().enumerate().rev().find(|(_, s)| s.is_some_and(|s| s <= position)).map(|(i, _)| i)
}

/// The lyrics, as `LyricsPanel`: the source, then the lines, the page gliding to the one sung; a timed line seeks there.
fn lyrics(ui: &mut Ui, view: &mut View, state: &State, track: &Track, size: f32) {
    let look = view.look;
    let lyrics = &state.lyrics;
    let ours = crate::lyrics_are_for(lyrics.track_key.as_deref(), track);
    if lyrics.loading || !ours {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.add_space(8.0);
            ui.label(RichText::new("Finding the lyrics…").color(look.subtext));
        });
        return;
    }
    if lyrics.sources.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let shown = lyrics.shown().map(|s| s.provider.clone());
            for source in lyrics.sources.iter().filter(|s| !s.lines.is_empty()) {
                if chip_with(ui, &look, None, &source.name, shown.as_deref() == Some(&source.provider), 28.0).clicked() {
                    view.send("lyricsProvider", json!({ "provider": source.provider }));
                }
            }
        });
        ui.add_space(10.0);
    }
    let Some(source) = lyrics.shown().filter(|s| !s.lines.is_empty()) else {
        ui.label(RichText::new(lyrics.error.clone().unwrap_or_else(|| "No lyrics found for this song.".into())).color(look.subtext));
        ui.add_space(10.0);
        if secondary(ui, &look, "Look again").clicked() {
            view.send("lyrics", json!({ "track": track_json(track), "force": true }));
        }
        return;
    };
    let starts: Vec<Option<u64>> = source.lines.iter().map(|l| l.start_ms).collect();
    let now = if source.synced { line_now(&starts, state.position_ms()) } else { None };
    if source.synced && state.playback.status == "playing" {
        // Up in time for the next line.
        let next = starts.iter().flatten().find(|s| **s > state.position_ms()).map_or(1000, |s| s - state.position_ms());
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(next.clamp(15, 1000)));
    }
    let id = ui.id().with(("sung", &track.key));
    let moved = ui.data(|d| d.get_temp::<Option<usize>>(id)) != Some(now);
    ui.data_mut(|d| d.insert_temp(id, now));
    egui::ScrollArea::vertical().id_salt(("lyrics", &track.key)).auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(8.0);
        for (i, sung) in source.lines.iter().enumerate() {
            let lit = ui.ctx().animate_bool_with_time(id.with(i), now == Some(i), if state.settings.animations { 0.3 } else { 0.0 });
            let past = now.is_some_and(|n| i < n);
            let quiet = if now.is_none() && !source.synced { 0.88 } else if past { 0.34 } else { 0.55 };
            let colour = look.ink(quiet + (1.0 - quiet) * lit);
            let text = if sung.text.trim().is_empty() { "· · ·" } else { sung.text.as_str() };
            let width = ui.available_width();
            // Always the same weight and size, so that lines never move under the one being sung.
            let words = laid(ui.painter(), text, look::semibold(size), look.text, width - 8.0, 6);
            let (rect, response) = ui.allocate_exact_size(vec2(width, words.size().y + size * 0.7), Sense::click());
            ui.painter().galley_with_override_text_color(rect.min + vec2(2.0, size * 0.35), words, colour);
            labelled(&response, text);
            if now == Some(i) && moved {
                let glide = if state.settings.animations { egui::style::ScrollAnimation::duration(0.45) } else { egui::style::ScrollAnimation::none() };
                response.scroll_to_me_animation(Some(Align::Center), glide);
            }
            if let Some(start) = sung.start_ms {
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    view.send("seek", json!({ "positionMs": start }));
                }
            }
        }
        if let Some(by) = &source.attribution {
            ui.add_space(10.0);
            ui.label(RichText::new(by).font(look::regular(11.0)).color(look.faint));
        }
    });
}

/// The chips Settings chooses the layout with.
pub fn picker(ui: &mut Ui, view: &mut View, state: &State) {
    let look: Look = view.look;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (name, title) in LAYOUTS {
            if chip(ui, &look, title, layout_is(state, name)).clicked() {
                view.send("nowPlayingLayout", json!({ "name": name }));
            }
        }
    });
}

/// The song's cover at the head of the panel, for pages without it.
pub fn panel_song(ui: &mut Ui, view: &mut View, track: &Track) {
    let look = view.look;
    ui.horizontal(|ui| {
        let art = view.cover(track.artwork_url.as_deref());
        cover(ui, &look, art.as_deref(), 44.0, 8.0);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(egui::Label::new(RichText::new(&track.title).font(look::semibold(14.0)).color(look.text)).truncate());
            ui.add(egui::Label::new(RichText::new(&track.artist_line).font(look::regular(12.0)).color(look.ink(0.62))).truncate());
        });
    });
    ui.add_space(12.0);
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
}
