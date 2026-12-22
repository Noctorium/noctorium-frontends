//! The seek bar, in each of Noctorium's sixteen styles: Base's `SeekBar` numbers and the Kotlin desktop's drawing of
//! them, so the same song has the same bars and a ruler the same ticks here.

use crate::app::{labelled, View};
use crate::clock;
use crate::look::{self, mix, Look};
use eframe::egui::{self, epaint, pos2, vec2, Align2, Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui};
use noctorium_client::State;
use serde_json::json;
use std::f32::consts::TAU;

/// Where the times are written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Times {
    /// One at each end.
    Ends,
    /// "0:58 / 2:31" after the bar.
    After,
    None,
}

/// What a bar is drawn from, besides its place.
pub struct Song<'a> {
    pub fraction: f32,
    /// The song is loaded and its length known, so there is a handle.
    pub head: bool,
    pub key: Option<&'a str>,
    pub duration_ms: u64,
    /// 0 to 1: how far the wave has travelled, and how high it stands.
    pub phase: f32,
    pub amplitude: f32,
    /// The pointer is on the bar.
    pub hot: bool,
}

/// The time the right-hand figure shows, as Noctorium's time display says.
pub fn trailing(state: &State, position: u64, duration: u64) -> String {
    if duration == 0 {
        "--:--".into()
    } else if state.settings.time_display == "REMAINING" {
        format!("-{}", clock(duration.saturating_sub(position)))
    } else {
        clock(duration)
    }
}

pub fn duration(state: &State) -> u64 {
    state.playback.duration_ms.max(state.current().and_then(|t| t.duration_ms).unwrap_or(0))
}

/// How far through the song is, or is held.
pub fn fraction(view: &View, state: &State) -> f32 {
    let duration = duration(state);
    view.seeking.unwrap_or(if duration > 0 { state.position_ms() as f32 / duration as f32 } else { 0.0 }).clamp(0.0, 1.0)
}

/// Whether the style in force moves by itself while the music plays.
pub fn moves(state: &State) -> bool {
    state.settings.animations && matches!(state.settings.progress_bar_style.as_str(), "WAVE" | "NEON")
}

/// The seek bar, `width` wide with its times. Held, it follows the pointer; let go, Noctorium seeks there.
pub fn seek_bar(ui: &mut Ui, view: &mut View, state: &State, width: f32, times: Times) {
    seek_bar_in(ui, view, state, width, times, false);
}

/// The seek bar; `compact` is no taller than a line, for one set inside something else.
pub fn seek_bar_in(ui: &mut Ui, view: &mut View, state: &State, width: f32, times: Times, compact: bool) {
    let look = view.look;
    let duration = duration(state);
    let position = view.seeking.map_or(state.position_ms(), |f| (f * duration as f32) as u64);
    let style = state.settings.progress_bar_style.as_str();
    let height = if compact { 24.0 } else if style == "BARS" { 36.0 } else { 30.0 };
    let (whole, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let font = look::regular(if compact { 10.0 } else { 11.0 });
    let quiet = look.ink(0.68);
    let trailing = trailing(state, position, duration);
    let room = |text: &str| ui.painter().layout_no_wrap(text.to_string(), font.clone(), quiet).size().x;
    let rect = match times {
        Times::Ends => {
            let side = room("00:00").max(room(&trailing)) + if compact { 8.0 } else { 14.0 };
            ui.painter().text(whole.left_center(), Align2::LEFT_CENTER, clock(position), font.clone(), quiet);
            ui.painter().text(whole.right_center(), Align2::RIGHT_CENTER, &trailing, font.clone(), quiet);
            whole.shrink2(vec2(side, 0.0))
        }
        Times::After => {
            let text = format!("{} / {trailing}", clock(position));
            ui.painter().text(whole.right_center(), Align2::RIGHT_CENTER, &text, font.clone(), quiet);
            Rect::from_min_max(whole.min, pos2(whole.right() - room(&format!("00{text}")) - 6.0, whole.bottom()))
        }
        Times::None => whole,
    };
    if rect.width() < 8.0 {
        return;
    }
    let response = seek_area(ui, view, state, rect);
    let playing = state.playback.status == "playing" && view.seeking.is_none();
    let moving = state.settings.animations;
    let amplitude = ui.ctx().animate_bool_with_time(ui.id().with("wave"), playing, if moving { 0.45 } else { 0.0 });
    let song = Song {
        fraction: fraction(view, state),
        head: duration > 0 && state.playback.status != "resolving" && state.playback.track.is_some(),
        key: state.current().map(|t| t.key.as_str()).filter(|_| duration > 0),
        duration_ms: duration,
        phase: if moving { (ui.input(|i| i.time) / if style == "NEON" { 2.6 } else { 1.6 }).fract() as f32 } else { 0.0 },
        amplitude,
        hot: response.hovered() || response.dragged(),
    };
    draw(&ui.painter().with_clip_rect(rect.expand2(vec2(12.0, 2.0)).intersect(ui.clip_rect())), &look, style, rect, &song);
}

/// The part of any bar that seeks: a click or a drag anywhere on it.
pub fn seek_area(ui: &mut Ui, view: &mut View, state: &State, rect: Rect) -> egui::Response {
    let duration = duration(state);
    let response = ui.interact(rect, ui.id().with(("seek", rect.width() as i32)), Sense::click_and_drag());
    labelled(&response, "Seek");
    if duration == 0 {
        return response;
    }
    let at = |p: Pos2| ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    if response.dragged() || response.is_pointer_button_down_on() {
        if let Some(p) = response.interact_pointer_pos() {
            view.seeking = Some(at(p));
        }
    }
    if response.drag_stopped() || response.clicked() {
        if let Some(f) = view.seeking.take().or(response.interact_pointer_pos().map(at)) {
            view.send("seek", json!({ "positionMs": (f * duration as f32) as u64 }));
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A rectangle running from one colour to another, left to right or top to bottom.
pub fn gradient(painter: &egui::Painter, rect: Rect, from: Color32, to: Color32, across: bool) {
    let mut mesh = Mesh::default();
    let (a, b, c, d) = if across { (from, to, to, from) } else { (from, from, to, to) };
    for (at, colour) in [(rect.left_top(), a), (rect.right_top(), b), (rect.right_bottom(), c), (rect.left_bottom(), d)] {
        mesh.colored_vertex(at, colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// A soft round light, strongest in the middle.
fn glow(painter: &egui::Painter, centre: Pos2, radius: f32, colour: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, colour);
    for i in 0..=24 {
        let turn = i as f32 / 24.0 * TAU;
        mesh.colored_vertex(centre + vec2(turn.cos(), turn.sin()) * radius, Color32::TRANSPARENT);
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A line with round ends.
fn line(painter: &egui::Painter, from: f32, to: f32, y: f32, thick: f32, colour: Color32) {
    painter.rect_filled(Rect::from_min_max(pos2(from - thick / 2.0, y - thick / 2.0), pos2(to + thick / 2.0, y + thick / 2.0)), thick / 2.0, colour);
}

pub fn draw(p: &egui::Painter, look: &Look, style: &str, rect: Rect, song: &Song) {
    let track = look.ink(0.22);
    let filled = look.accent;
    let y = rect.center().y;
    let left = rect.left();
    let head = left + rect.width() * song.fraction;
    let started = song.fraction > 0.0;
    let band = |x0: f32, x1: f32, height: f32| Rect::from_min_max(pos2(x0, y - height / 2.0), pos2(x1, y + height / 2.0));
    match style {
        "MATERIAL" => {
            line(p, left, rect.right(), y, 4.0, track);
            if started {
                line(p, left, head, y, 4.0, filled);
            }
            if song.head {
                p.circle_filled(pos2(head, y), if song.hot { 11.0 } else { 9.0 }, filled);
            }
        }
        "WAVE" => {
            line(p, head, rect.right(), y, 3.0, track);
            if started {
                let at = |x: f32| pos2(x, y + (((x - left) / 20.0 - song.phase) * TAU).sin() * 4.0 * song.amplitude);
                let mut points: Vec<Pos2> = (0..=((head - left) / 2.0) as usize).map(|i| at(left + i as f32 * 2.0)).collect();
                points.push(at(head));
                p.add(Shape::line(points, Stroke::new(3.0_f32, filled)));
            }
            if song.head {
                p.circle_filled(pos2(head, y), 6.0, filled);
            }
        }
        "SEGMENTS" => {
            let count = ((rect.width() / 15.0) as usize).max(4);
            let pitch = rect.width() / count as f32;
            for i in 0..count {
                let x = left + i as f32 * pitch;
                p.rect_filled(band(x, x + (pitch * 0.72).max(1.0), 10.0), 2.5, if x < head { filled } else { track });
            }
        }
        "CAPSULE" => {
            p.rect_filled(band(left, rect.right(), 10.0), 5.0, track);
            if started {
                p.rect_filled(band(left, head.max(left + 10.0), 10.0), 5.0, filled);
            }
        }
        "CLASSIC" => classic(p, rect, head, song.head, track, filled),
        "BARS" => bars(p, rect, head, song.key, track, filled),
        "BEADS" => {
            let count = ((rect.width() / 10.0) as usize).max(4);
            let step = rect.width() / count as f32;
            let reached = song.head.then(|| ((song.fraction * count as f32) as usize).min(count - 1));
            for i in 0..count {
                let centre = pos2(left + (i as f32 + 0.5) * step, y);
                if Some(i) == reached {
                    glow(p, centre, 11.0, filled.gamma_multiply(0.38));
                    p.circle_filled(centre, 5.0, filled);
                } else {
                    let played = reached.map_or(centre.x <= head, |r| i < r);
                    p.circle_filled(centre, 2.5, if played { filled } else { track });
                }
            }
        }
        "NEON" => {
            let tube = if look.light { filled } else { mix(filled, Color32::WHITE, 0.38) };
            // Dashes anchored to the bar rather than to the spark, or they would crawl along with it.
            let mut x = left;
            while x < rect.right() {
                let (from, to) = (x.max(head + 5.0), (x + 6.0).min(rect.right()));
                if from < to {
                    line(p, from, to, y, 2.0, track);
                }
                x += 11.0;
            }
            if started {
                for (spread, alpha) in [(1.0, 0.07), (0.62, 0.1), (0.36, 0.16), (0.16, 0.3)] {
                    line(p, left, head, y, 2.0 + 16.0 * spread, filled.gamma_multiply(alpha));
                }
                line(p, left, head, y, 2.0, tube);
            }
            if song.head {
                let spark = 1.0 - song.amplitude * 0.45 * (0.5 - 0.5 * (song.phase * TAU).cos());
                glow(p, pos2(head, y), 8.0 * (0.9 + 0.3 * spark), tube.gamma_multiply(0.7 + 0.3 * spark));
                p.circle_filled(pos2(head, y), 3.2, Color32::WHITE);
            }
        }
        "RULER" => {
            let top = y - 11.0;
            let base = top + 22.0;
            for (at, major) in ruler_ticks(song.duration_ms, (rect.width() / 8.0) as usize) {
                let x = (left + at * rect.width()).round() + 0.5;
                let colour = if x <= head { filled } else if major { look.ink(0.42) } else { track };
                p.vline(x, (base - if major { 12.0 } else { 6.0 })..=base, Stroke::new(if major { 1.5_f32 } else { 1.0 }, colour));
            }
            p.hline(rect.x_range(), base, Stroke::new(1.0_f32, track));
            if started {
                p.hline(left..=head, base, Stroke::new(2.0_f32, filled));
            }
            if song.head {
                p.vline(head, (top + 8.0)..=base, Stroke::new(1.0_f32, filled.gamma_multiply(0.45)));
                let x = head.clamp(left + 4.0, rect.right() - 4.0);
                p.add(Shape::convex_polygon(vec![pos2(x - 4.0, top), pos2(x + 4.0, top), pos2(x, top + 8.0)], filled, Stroke::NONE));
            }
        }
        "LUNA" => luna(p, look, rect, head, song.head, song.hot),
        "SLIDER" => {
            p.rect_filled(band(left, rect.right(), 4.0), 2.0, track);
            if started {
                p.rect_filled(band(left, head.max(left + 4.0), 4.0), 2.0, filled);
            }
            if song.head {
                let centre = pos2(head.clamp(left + 7.0, (rect.right() - 7.0).max(left + 7.0)), y);
                p.circle_filled(centre + vec2(0.0, 0.5), 8.0, Color32::from_black_alpha(56));
                p.circle(centre, 6.25, if song.hot { mix(filled, look.card, 0.25) } else { look.card }, Stroke::new(1.5_f32, filled));
            }
        }
        "GRADIENT" => {
            p.rect_filled(band(left, rect.right(), 6.0), 3.0, look.ink(0.13));
            if started {
                let end = head.max(left + 6.0);
                p.rect_filled(band(left, left + 6.0, 6.0), 3.0, filled.gamma_multiply(0.12));
                gradient(p, band(left + 3.0, end, 6.0), filled.gamma_multiply(0.12), filled, true);
            }
            if song.head {
                p.circle_filled(pos2(head, y), 5.7, filled);
            }
        }
        "DOTTED" => {
            let mut x = left + 3.5;
            while x < rect.right() {
                if x > head {
                    p.circle_filled(pos2(x, y), 1.5, look.ink(0.4));
                }
                x += 7.0;
            }
            if started {
                line(p, left, head, y, 3.0, filled);
            }
            if song.head {
                p.circle_filled(pos2(head, y), 6.0, filled);
            }
        }
        "THICK" => {
            let thick = rect.height().min(18.0);
            p.rect_filled(band(left, rect.right(), thick), thick / 2.0, track);
            let end = head.max(left + thick);
            if started {
                p.rect_filled(band(left, end, thick), thick / 2.0, filled);
            }
            if song.head {
                p.rect_filled(Rect::from_center_size(pos2(end - thick / 2.0, y), vec2(3.0, thick * 0.56)), 1.5, look.card);
            }
        }
        "CASSETTE" => {
            let most = (rect.height() / 2.0).min(11.0);
            let (from, to) = (left + most, rect.right() - most);
            let foot = y + most - 2.0;
            let at = from + (to - from) * song.fraction;
            p.hline(from..=to, foot, Stroke::new(2.0_f32, track));
            if started {
                p.hline(from..=at, foot, Stroke::new(2.0_f32, filled));
            }
            if song.head {
                p.circle_filled(pos2(at, foot), 4.0, filled);
            }
            for (x, share, colour) in [(from, 1.0 - song.fraction, look.ink(0.44)), (to, song.fraction, filled.gamma_multiply(0.75))] {
                let middle = pos2(x, y);
                p.circle_filled(middle, reel_radius(share) * most / 11.0, colour);
                let hub = 4.0 * most / 11.0;
                p.circle_filled(middle, hub, look.card);
                for spoke in 0..3 {
                    let turn = song.fraction * 40.0 + spoke as f32 * TAU / 3.0;
                    p.line_segment([middle, middle + vec2(turn.cos(), turn.sin()) * hub * 0.85], Stroke::new(1.5_f32, filled));
                }
            }
        }
        // Minimal, and anything newer than this window.
        _ => {
            line(p, left, rect.right(), y, 3.0, track);
            if started {
                line(p, left, head, y, 3.0, filled);
            }
            if song.head {
                p.circle_filled(pos2(head, y), if song.hot { 7.0 } else { 6.0 }, filled);
            }
        }
    }
}

/// Windows 98's progress bar under its trackbar's thumb.
fn classic(p: &egui::Painter, rect: Rect, head: f32, thumb: bool, track: Color32, filled: Color32) {
    let well = Rect::from_center_size(rect.center(), vec2(rect.width(), 14.0));
    p.rect_filled(well, 0.0, track);
    bevel(p, well, Color32::from_black_alpha(140), Color32::from_white_alpha(217));
    let mut x = well.left() + 2.0;
    while x < head && x < well.right() - 2.0 {
        p.rect_filled(Rect::from_min_max(pos2(x, well.top() + 2.0), pos2((x + 8.0).min(well.right() - 2.0), well.bottom() - 2.0)), 0.0, filled);
        x += 10.0;
    }
    if thumb {
        let left = (head - 5.5).clamp(rect.left(), (rect.right() - 11.0).max(rect.left()));
        let face = Rect::from_min_size(pos2(left, rect.center().y - 11.0), vec2(11.0, 22.0));
        p.rect_filled(face, 0.0, Color32::from_rgb(0xc0, 0xc0, 0xc0));
        bevel(p, face, Color32::from_white_alpha(217), Color32::from_black_alpha(178));
    }
}

/// A one-pixel edge: `lit` along the top and left, `dark` along the foot and right.
fn bevel(p: &egui::Painter, rect: Rect, lit: Color32, dark: Color32) {
    let edge = |min: Pos2, max: Pos2, colour| p.rect_filled(Rect::from_min_max(min, max), 0.0, colour);
    edge(rect.left_top(), pos2(rect.right(), rect.top() + 1.0), lit);
    edge(rect.left_top(), pos2(rect.left() + 1.0, rect.bottom()), lit);
    edge(pos2(rect.left(), rect.bottom() - 1.0), rect.right_bottom(), dark);
    edge(pos2(rect.right() - 1.0, rect.top()), rect.right_bottom(), dark);
}

/// The song as bars, each over a faint reflection.
fn bars(p: &egui::Painter, rect: Rect, head: f32, key: Option<&str>, track: Color32, filled: Color32) {
    let count = ((rect.width() / 5.0) as usize).max(8);
    let step = rect.width() / count as f32;
    let tallest = ((rect.height() - 1.0) / 1.3).min(22.0);
    let base = ((rect.center().y - (1.0 + tallest * 1.3) / 2.0) + tallest).round();
    let heights = key.map(|k| bar_heights(k, count));
    for i in 0..count {
        let x = (rect.left() + i as f32 * step + (step - 3.0) / 2.0).floor();
        let height = (tallest * heights.as_ref().map_or(0.3, |h| h[i])).round().max(1.0);
        let bar = |p: &egui::Painter, colour: Color32| {
            p.rect_filled(Rect::from_min_max(pos2(x, base - height), pos2(x + 3.0, base)), 0.0, colour);
            gradient(p, Rect::from_min_max(pos2(x, base + 1.0), pos2(x + 3.0, base + 1.0 + height * 0.3)), colour.gamma_multiply(0.5), Color32::TRANSPARENT, false);
        };
        if x + 3.0 <= head {
            bar(p, filled);
        } else {
            bar(p, track);
            if x < head {
                bar(&p.with_clip_rect(Rect::from_min_max(p.clip_rect().min, pos2(head, p.clip_rect().max.y))), filled);
            }
        }
    }
}

/// Windows XP's progress bar, green whatever the accent, under its trackbar's thumb.
fn luna(p: &egui::Painter, look: &Look, rect: Rect, head: f32, thumb: bool, hot: bool) {
    let well = Rect::from_center_size(rect.center(), vec2(rect.width(), 14.0));
    p.rect_filled(well, 3.0, if look.light { Color32::WHITE } else { look.card });
    gradient(p, Rect::from_min_max(well.min + vec2(1.0, 1.0), pos2(well.right() - 1.0, well.top() + 6.3)), Color32::from_black_alpha(if look.light { 23 } else { 56 }), Color32::TRANSPARENT, false);
    let (pale, green) = (Color32::from_rgb(0xac, 0xed, 0xad), Color32::from_rgb(0x2e, 0xd3, 0x30));
    let mut x = well.left() + 2.0;
    while x < head && x < well.right() - 2.0 {
        let right = (x + 6.0).min(well.right() - 2.0);
        gradient(p, Rect::from_min_max(pos2(x, well.top() + 2.0), pos2(right, well.center().y)), pale, green, false);
        gradient(p, Rect::from_min_max(pos2(x, well.center().y), pos2(right, well.bottom() - 2.0)), green, pale, false);
        x += 8.0;
    }
    let edge = if look.light { Color32::from_rgb(0x8d, 0x8d, 0x8d) } else { Color32::from_white_alpha(71) };
    p.rect_stroke(well, 3.0, Stroke::new(1.0_f32, edge), epaint::StrokeKind::Inside);
    if !thumb {
        return;
    }
    let x = (head - 5.5).clamp(rect.left(), (rect.right() - 11.0).max(rect.left()));
    let top = rect.center().y - 10.5;
    let shape = vec![pos2(x + 1.5, top), pos2(x + 9.5, top), pos2(x + 11.0, top + 1.5), pos2(x + 11.0, top + 15.5), pos2(x + 5.5, top + 21.0), pos2(x, top + 15.5), pos2(x, top + 1.5)];
    let rim = if hot { Stroke::new(2.0_f32, Color32::from_rgb(0xf8, 0xb6, 0x36)) } else { Stroke::new(1.0_f32, Color32::from_rgb(0x4c, 0x60, 0x80)) };
    p.add(Shape::convex_polygon(shape, Color32::from_rgb(0xee, 0xee, 0xeb), rim));
}

/// How far a cassette's reel is wound, for `share` of the tape on it: in layers, so by its root.
fn reel_radius(share: f32) -> f32 {
    (16.0 + (121.0 - 16.0) * share.clamp(0.0, 1.0)).sqrt()
}

/// The heights of `count` bars for the song keyed `seed`, from 0.18 to 1, exactly as core's `SeekBar.barHeights`.
pub fn bar_heights(seed: &str, count: usize) -> Vec<f32> {
    const SECTIONS: usize = 8;
    const SAMPLES: usize = 160;
    let mut hash = 0x811c_9dc5u32;
    for unit in seed.encode_utf16() {
        hash = (hash ^ unit as u32).wrapping_mul(16_777_619);
    }
    let mut state = if hash == 0 { 0x9e37_79b9 } else { hash };
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / 16_777_216.0
    };
    let sections: Vec<f32> = (0..=SECTIONS).map(|_| 0.35 + 0.65 * next()).collect();
    let raw: Vec<f32> = (0..SAMPLES).map(|_| next()).collect();
    let beats: Vec<f32> = (0..SAMPLES).map(|i| (raw[i.saturating_sub(1)] + 2.0 * raw[i] + raw[(i + 1).min(SAMPLES - 1)]) / 4.0).collect();
    let read = |values: &[f32], along: f32| {
        let at = along.clamp(0.0, 1.0) * (values.len() - 1) as f32;
        let below = (at as usize).min(values.len() - 2);
        values[below] + (values[below + 1] - values[below]) * (at - below as f32)
    };
    (0..count)
        .map(|i| {
            let along = (i as f32 + 0.5) / count as f32;
            0.18 + 0.82 * (read(&sections, along) * (0.45 + 0.55 * read(&beats, along))).clamp(0.0, 1.0)
        })
        .collect()
}

/// Where a ruler's ticks fall, no more than `most`, and which mark a minute (or five, or thirty): core's `rulerTicks`.
pub fn ruler_ticks(duration_ms: u64, most: usize) -> Vec<(f32, bool)> {
    let seconds = duration_ms as f32 / 1000.0;
    let Some(step) = [5u64, 10, 15, 30, 60, 120, 300, 600].into_iter().find(|s| most > 0 && duration_ms > 0 && seconds / *s as f32 <= most as f32) else { return Vec::new() };
    let major = if step < 60 { 60 } else if step < 300 { 300 } else { 1800 };
    (1..).map(|n| n * step).take_while(|at| *at < seconds as u64).map(|at| (at as f32 / seconds, at % major == 0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_has_the_same_bars_as_everywhere() {
        let heights = bar_heights("YOUTUBE_MUSIC:abc", 60);
        assert_eq!(heights, bar_heights("YOUTUBE_MUSIC:abc", 60));
        assert_ne!(heights, bar_heights("YOUTUBE_MUSIC:abd", 60));
        assert!(heights.iter().all(|h| (0.18..=1.0).contains(h)));
        assert!(bar_heights("", 0).is_empty());
    }

    #[test]
    fn a_ruler_marks_the_minutes() {
        let ticks = ruler_ticks(200_000, 50);
        assert_eq!(ticks.len(), 39);
        assert_eq!(ticks.iter().filter(|t| t.1).count(), 3);
        assert!(ruler_ticks(0, 50).is_empty() && ruler_ticks(200_000, 0).is_empty());
    }
}
