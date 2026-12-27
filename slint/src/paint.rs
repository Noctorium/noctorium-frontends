//! What the screens cannot draw by themselves: the seek bar in its sixteen styles, the volume in its shapes and the
//! visualiser, each as paths in one unit to a pixel. After Base's numbers and the Kotlin desktop's drawing of them, so
//! the same song has the same bars and a ruler the same ticks here.

use crate::look::{faded, lit, mix, rgb, Look};
use crate::Shape;
use noctorium_client::desktop::seekbar::{bar_heights, reel_radius, ruler_ticks};
use noctorium_client::desktop::sound::Motion;
use noctorium_client::desktop::volume::{DIAL_FROM, DIAL_ROUND};
use slint::private_unstable_api::re_exports::{GradientStop, LinearGradientBrush};
use slint::{Brush, Color};
use std::f32::consts::TAU;
use std::fmt::Write;

/// How far past its ends the seek bar is drawn, for the handles that hang over them.
pub const PAST: f32 = 12.0;

/// A path under way: shapes in the same colours after one another are one path.
pub struct Painter {
    wide: f32,
    high: f32,
    done: Vec<(String, Brush, Brush, f32)>,
}

const NONE: Brush = Brush::SolidColor(Color::from_argb_u8(0, 0, 0, 0));

impl Painter {
    /// For an element `wide` by `high`, which gradients are measured over.
    pub fn new(wide: f32, high: f32) -> Painter {
        Painter { wide: wide.max(1.0), high: high.max(1.0), done: Vec::new() }
    }

    fn add(&mut self, path: &str, fill: Brush, stroke: Brush, thick: f32, joins: bool) {
        match self.done.last_mut() {
            Some((so_far, f, s, t)) if joins && *f == fill && *s == stroke && *t == thick => so_far.push_str(path),
            _ => self.done.push((path.to_string(), fill, stroke, thick)),
        }
    }

    fn fill(&mut self, path: &str, brush: impl Into<Brush>) {
        self.add(path, brush.into(), NONE, 0.0, true);
    }

    fn stroke(&mut self, path: &str, colour: Color, thick: f32) {
        self.add(path, NONE, colour.into(), thick, true);
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, round: f32, brush: impl Into<Brush>) {
        self.fill(&rounded(x0, y0, x1, y1, round), brush);
    }

    fn disc(&mut self, x: f32, y: f32, r: f32, colour: Color) {
        self.fill(&circle(x, y, r), colour);
    }

    /// A line with round ends that reach past its own.
    fn line(&mut self, from: f32, to: f32, y: f32, thick: f32, colour: Color) {
        self.rect(from - thick / 2.0, y - thick / 2.0, to + thick / 2.0, y + thick / 2.0, thick / 2.0, colour);
    }

    /// A soft round light, strongest in the middle: discs over one another.
    fn glow(&mut self, x: f32, y: f32, r: f32, colour: Color) {
        for i in 1..=6 {
            self.add(&circle(x, y, r * i as f32 / 6.5), faded(colour, 0.24).into(), NONE, 0.0, false);
        }
    }

    /// Colours down the element, each at its height in it.
    fn down(&self, stops: &[(f32, Color)]) -> Brush {
        self.gradient(180.0, self.high, stops)
    }

    /// Colours along the element, each at its place in it.
    fn along(&self, stops: &[(f32, Color)]) -> Brush {
        self.gradient(90.0, self.wide, stops)
    }

    fn gradient(&self, angle: f32, over: f32, stops: &[(f32, Color)]) -> Brush {
        LinearGradientBrush::new(angle, stops.iter().map(|&(at, color)| GradientStop { position: (at / over).clamp(0.0, 1.0), color })).into()
    }

    pub fn shapes(self) -> Vec<Shape> {
        self.done.into_iter().map(|(path, fill, stroke, thick)| Shape { path: path.into(), fill, stroke, thick }).collect()
    }
}

fn circle(x: f32, y: f32, r: f32) -> String {
    format!("M{:.2} {y:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {y:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {y:.2}Z", x - r, x + r, x - r)
}

fn rounded(x0: f32, y0: f32, x1: f32, y1: f32, round: f32) -> String {
    let r = round.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    if x1 <= x0 || y1 <= y0 {
        return String::new();
    }
    if r < 0.1 {
        return format!("M{x0:.2} {y0:.2}L{x1:.2} {y0:.2}L{x1:.2} {y1:.2}L{x0:.2} {y1:.2}Z");
    }
    let (l, rt, t, b) = (x0 + r, x1 - r, y0 + r, y1 - r);
    format!("M{l:.2} {y0:.2}L{rt:.2} {y0:.2}A{r:.2} {r:.2} 0 0 1 {x1:.2} {t:.2}L{x1:.2} {b:.2}A{r:.2} {r:.2} 0 0 1 {rt:.2} {y1:.2}L{l:.2} {y1:.2}A{r:.2} {r:.2} 0 0 1 {x0:.2} {b:.2}L{x0:.2} {t:.2}A{r:.2} {r:.2} 0 0 1 {l:.2} {y0:.2}Z")
}

fn poly(points: &[(f32, f32)], closed: bool) -> String {
    let mut path = String::with_capacity(points.len() * 14);
    for (i, (x, y)) in points.iter().enumerate() {
        let _ = write!(path, "{}{x:.2} {y:.2}", if i == 0 { 'M' } else { 'L' });
    }
    if closed {
        path.push('Z');
    }
    path
}

fn black(alpha: u8) -> Color {
    Color::from_argb_u8(alpha, 0, 0, 0)
}

fn white(alpha: u8) -> Color {
    Color::from_argb_u8(alpha, 255, 255, 255)
}

// ---------------------------------------------------------------------------------------------------- the seek bar

/// What a seek bar is drawn from, besides its size.
pub struct Song<'a> {
    pub fraction: f32,
    /// The song is loaded and its length known, so there is a handle.
    pub head: bool,
    pub key: &'a str,
    pub duration_ms: u64,
    /// 0 to 1: how far the wave has travelled, and how high it stands.
    pub phase: f32,
    pub amplitude: f32,
    /// The pointer is on the bar.
    pub hot: bool,
}

/// The seek bar, `w` by `h`, in an element [PAST] wider at each side.
pub fn seek(look: &Look, style: &str, w: f32, h: f32, song: &Song) -> Vec<Shape> {
    let p = &mut Painter::new(w + PAST * 2.0, h);
    let track = look.ink(0.22);
    let filled = look.accent;
    let y = h / 2.0;
    let (left, right) = (PAST, PAST + w);
    let head = left + w * song.fraction;
    let started = song.fraction > 0.0;
    let band = |p: &mut Painter, x0: f32, x1: f32, high: f32, round: f32, colour: Color| p.rect(x0, y - high / 2.0, x1, y + high / 2.0, round, colour);
    match style {
        "MATERIAL" => {
            p.line(left, right, y, 4.0, track);
            if started {
                p.line(left, head, y, 4.0, filled);
            }
            if song.head {
                p.disc(head, y, if song.hot { 11.0 } else { 9.0 }, filled);
            }
        }
        "WAVE" => {
            p.line(head, right, y, 3.0, track);
            if started {
                let at = |x: f32| (x, y + (((x - left) / 20.0 - song.phase) * TAU).sin() * 4.0 * song.amplitude);
                let mut points: Vec<_> = (0..=((head - left) / 2.0) as usize).map(|i| at(left + i as f32 * 2.0)).collect();
                points.push(at(head));
                p.stroke(&poly(&points, false), filled, 3.0);
            }
            if song.head {
                p.disc(head, y, 6.0, filled);
            }
        }
        "SEGMENTS" => {
            let count = ((w / 15.0) as usize).max(4);
            let pitch = w / count as f32;
            for i in 0..count {
                let x = left + i as f32 * pitch;
                band(p, x, x + (pitch * 0.72).max(1.0), 10.0, 2.5, if x < head { filled } else { track });
            }
        }
        "CAPSULE" => {
            band(p, left, right, 10.0, 5.0, track);
            if started {
                band(p, left, head.max(left + 10.0), 10.0, 5.0, filled);
            }
        }
        "CLASSIC" => {
            let (top, foot) = (y - 7.0, y + 7.0);
            p.rect(left, top, right, foot, 0.0, track);
            bevel(p, left, top, right, foot, black(140), white(217));
            let mut x = left + 2.0;
            while x < head && x < right - 2.0 {
                p.rect(x, top + 2.0, (x + 8.0).min(right - 2.0), foot - 2.0, 0.0, filled);
                x += 10.0;
            }
            if song.head {
                let x = (head - 5.5).clamp(left, (right - 11.0).max(left));
                p.rect(x, y - 11.0, x + 11.0, y + 11.0, 0.0, rgb(0xc0c0c0));
                bevel(p, x, y - 11.0, x + 11.0, y + 11.0, white(217), black(178));
            }
        }
        "BARS" => {
            // Each over a faint reflection.
            let count = ((w / 5.0) as usize).max(8);
            let step = w / count as f32;
            let tallest = ((h - 1.0) / 1.3).min(22.0);
            let base = ((y - (1.0 + tallest * 1.3) / 2.0) + tallest).round();
            let heights = (!song.key.is_empty() && song.duration_ms > 0).then(|| bar_heights(song.key, count));
            let place = |i: usize| {
                let x = (left + i as f32 * step + (step - 3.0) / 2.0).floor();
                (x, (tallest * heights.as_ref().map_or(0.3, |all| all[i])).round().max(1.0))
            };
            let below = |p: &Painter, c: Color| p.down(&[(base, faded(c, 0.4)), (base + 1.0 + tallest * 0.3, faded(c, 0.0))]);
            let (under_track, under_filled) = (below(p, track), below(p, filled));
            for (colour, under, lit) in [(track, under_track, false), (filled, under_filled, true)] {
                let mut mirror = String::new();
                for i in 0..count {
                    let (x, high) = place(i);
                    let (from, to) = if lit { (x, (x + 3.0).min(head)) } else { (x.max(head), x + 3.0) };
                    p.rect(from, base - high, to, base, 0.0, colour);
                    mirror += &rounded(from, base + 1.0, to, base + 1.0 + high * 0.3, 0.0);
                }
                p.fill(&mirror, under);
            }
        }
        "BEADS" => {
            let count = ((w / 10.0) as usize).max(4);
            let step = w / count as f32;
            let reached = song.head.then(|| ((song.fraction * count as f32) as usize).min(count - 1));
            for i in (0..count).filter(|i| Some(*i) != reached) {
                let x = left + (i as f32 + 0.5) * step;
                p.disc(x, y, 2.5, if reached.map_or(x <= head, |r| i < r) { filled } else { track });
            }
            if let Some(i) = reached {
                let x = left + (i as f32 + 0.5) * step;
                p.glow(x, y, 11.0, faded(filled, 0.38));
                p.disc(x, y, 5.0, filled);
            }
        }
        "NEON" => {
            let tube = if look.light { filled } else { mix(filled, rgb(0xffffff), 0.38) };
            // Dashes anchored to the bar rather than to the spark, or they would crawl along with it.
            let mut x = left;
            while x < right {
                let (from, to) = (x.max(head + 5.0), (x + 6.0).min(right));
                if from < to {
                    p.line(from, to, y, 2.0, track);
                }
                x += 11.0;
            }
            if started {
                for (spread, alpha) in [(1.0, 0.07), (0.62, 0.1), (0.36, 0.16), (0.16, 0.3)] {
                    p.line(left, head, y, 2.0 + 16.0 * spread, faded(filled, alpha));
                }
                p.line(left, head, y, 2.0, tube);
            }
            if song.head {
                let spark = 1.0 - song.amplitude * 0.45 * (0.5 - 0.5 * (song.phase * TAU).cos());
                p.glow(head, y, 8.0 * (0.9 + 0.3 * spark), faded(tube, 0.7 + 0.3 * spark));
                p.disc(head, y, 3.2, rgb(0xffffff));
            }
        }
        "RULER" => {
            let top = y - 11.0;
            let base = top + 22.0;
            let upright = |p: &mut Painter, x: f32, from: f32, thick: f32, colour: Color| p.rect(x - thick / 2.0, from, x + thick / 2.0, base, 0.0, colour);
            for (at, major) in ruler_ticks(song.duration_ms, (w / 8.0) as usize) {
                let x = (left + at * w).round() + 0.5;
                let colour = if x <= head { filled } else if major { look.ink(0.42) } else { track };
                upright(p, x, base - if major { 12.0 } else { 6.0 }, if major { 1.5 } else { 1.0 }, colour);
            }
            p.rect(left, base - 0.5, right, base + 0.5, 0.0, track);
            if started {
                p.rect(left, base - 1.0, head, base + 1.0, 0.0, filled);
            }
            if song.head {
                upright(p, head, top + 8.0, 1.0, faded(filled, 0.45));
                let x = head.clamp(left + 4.0, right - 4.0);
                p.fill(&poly(&[(x - 4.0, top), (x + 4.0, top), (x, top + 8.0)], true), filled);
            }
        }
        "LUNA" => luna(p, look, left, right, y, head, song),
        "SLIDER" => {
            band(p, left, right, 4.0, 2.0, track);
            if started {
                band(p, left, head.max(left + 4.0), 4.0, 2.0, filled);
            }
            if song.head {
                let x = head.clamp(left + 7.0, (right - 7.0).max(left + 7.0));
                p.disc(x, y + 0.5, 8.0, black(56));
                let face = if song.hot { mix(filled, look.card, 0.25) } else { look.card };
                p.add(&circle(x, y, 6.25), face.into(), filled.into(), 1.5, false);
            }
        }
        "GRADIENT" => {
            band(p, left, right, 6.0, 3.0, look.ink(0.13));
            if started {
                let end = head.max(left + 6.0);
                let brush = p.along(&[(left, faded(filled, 0.12)), (end, filled)]);
                p.rect(left, y - 3.0, end, y + 3.0, 3.0, brush);
            }
            if song.head {
                p.disc(head, y, 5.7, filled);
            }
        }
        "DOTTED" => {
            let mut x = left + 3.5;
            while x < right {
                if x > head {
                    p.disc(x, y, 1.5, look.ink(0.4));
                }
                x += 7.0;
            }
            if started {
                p.line(left, head, y, 3.0, filled);
            }
            if song.head {
                p.disc(head, y, 6.0, filled);
            }
        }
        "THICK" => {
            let thick = h.min(18.0);
            band(p, left, right, thick, thick / 2.0, track);
            let end = head.max(left + thick);
            if started {
                band(p, left, end, thick, thick / 2.0, filled);
            }
            if song.head {
                let x = end - thick / 2.0;
                band(p, x - 1.5, x + 1.5, thick * 0.56, 1.5, look.card);
            }
        }
        "CASSETTE" => {
            let most = (h / 2.0).min(11.0);
            let (from, to) = (left + most, right - most);
            let foot = y + most - 2.0;
            let at = from + (to - from) * song.fraction;
            p.rect(from, foot - 1.0, to, foot + 1.0, 0.0, track);
            if started {
                p.rect(from, foot - 1.0, at, foot + 1.0, 0.0, filled);
            }
            if song.head {
                p.disc(at, foot, 4.0, filled);
            }
            for (x, share, colour) in [(from, 1.0 - song.fraction, look.ink(0.44)), (to, song.fraction, faded(filled, 0.75))] {
                p.disc(x, y, reel_radius(share) * most / 11.0, colour);
                let hub = 4.0 * most / 11.0;
                p.disc(x, y, hub, look.card);
                for spoke in 0..3 {
                    let turn = song.fraction * 40.0 + spoke as f32 * TAU / 3.0;
                    p.stroke(&poly(&[(x, y), (x + turn.cos() * hub * 0.85, y + turn.sin() * hub * 0.85)], false), filled, 1.5);
                }
            }
        }
        // Minimal, and anything newer than this window.
        _ => {
            p.line(left, right, y, 3.0, track);
            if started {
                p.line(left, head, y, 3.0, filled);
            }
            if song.head {
                p.disc(head, y, if song.hot { 7.0 } else { 6.0 }, filled);
            }
        }
    }
    std::mem::replace(p, Painter::new(0.0, 0.0)).shapes()
}

/// A one-pixel edge: `lit` along the top and left, `dark` along the foot and right.
fn bevel(p: &mut Painter, x0: f32, y0: f32, x1: f32, y1: f32, lit: Color, dark: Color) {
    p.rect(x0, y0, x1, y0 + 1.0, 0.0, lit);
    p.rect(x0, y0, x0 + 1.0, y1, 0.0, lit);
    p.rect(x0, y1 - 1.0, x1, y1, 0.0, dark);
    p.rect(x1 - 1.0, y0, x1, y1, 0.0, dark);
}

/// Windows XP's progress bar, green whatever the accent, under its trackbar's thumb.
fn luna(p: &mut Painter, look: &Look, left: f32, right: f32, y: f32, head: f32, song: &Song) {
    let (top, foot) = (y - 7.0, y + 7.0);
    p.rect(left, top, right, foot, 3.0, if look.light { rgb(0xffffff) } else { look.card });
    let shade = p.down(&[(top + 1.0, black(if look.light { 23 } else { 56 })), (top + 6.3, black(0))]);
    p.rect(left + 1.0, top + 1.0, right - 1.0, top + 6.3, 2.0, shade);
    let (pale, green) = (rgb(0xacedad), rgb(0x2ed330));
    let cells = p.down(&[(top + 2.0, pale), (y, green), (foot - 2.0, pale)]);
    let mut x = left + 2.0;
    while x < head && x < right - 2.0 {
        p.rect(x, top + 2.0, (x + 6.0).min(right - 2.0), foot - 2.0, 0.0, cells.clone());
        x += 8.0;
    }
    p.stroke(&rounded(left + 0.5, top + 0.5, right - 0.5, foot - 0.5, 2.5), if look.light { rgb(0x8d8d8d) } else { white(71) }, 1.0);
    if song.head {
        let x = (head - 5.5).clamp(left, (right - 11.0).max(left));
        let t = y - 10.5;
        let thumb = poly(&[(x + 1.5, t), (x + 9.5, t), (x + 11.0, t + 1.5), (x + 11.0, t + 15.5), (x + 5.5, t + 21.0), (x, t + 15.5), (x, t + 1.5)], true);
        let (rim, thick) = if song.hot { (rgb(0xf8b636), 2.0) } else { (rgb(0x4c6080), 1.0) };
        p.add(&thumb, rgb(0xeeeeeb).into(), rim.into(), thick, false);
    }
}

// ------------------------------------------------------------------------------------------------------ the volume

/// The volume in one of its shapes, in its style's colours (`look` is [Look::volume]'s).
pub fn face(look: &Look, style: &str, shape: &str, w: f32, h: f32, level: f32, hot: bool) -> Vec<Shape> {
    let mut p = Painter::new(w, h);
    let (track, on) = (look.ink(0.2), lit(look, style, level));
    match shape {
        "VERTICAL" => {
            let (top, foot, x) = (12.0, h - 12.0, w / 2.0);
            let y = foot - (foot - top) * level;
            p.rect(x - 3.0, top, x + 3.0, foot, 3.0, track);
            p.rect(x - 3.0, y, x + 3.0, foot, 3.0, on);
            p.disc(x, y, 9.0, on);
        }
        "DIAL" => {
            let at = |share: f32, r: f32| {
                let turn = (DIAL_FROM + DIAL_ROUND * share).to_radians();
                (w / 2.0 + turn.cos() * r, h / 2.0 + turn.sin() * r)
            };
            let arc = |share: f32| poly(&(0..=48).map(|i| at(share * i as f32 / 48.0, 63.0)).collect::<Vec<_>>(), false);
            p.stroke(&arc(1.0), track, 8.0);
            if level > 0.0 {
                p.stroke(&arc(level), on, 8.0);
            }
            p.add(&circle(w / 2.0, h / 2.0, 48.0), look.raised.into(), look.line.into(), 1.0, false);
            let (x, y) = at(level, 42.0);
            p.disc(x, y, 3.5, on);
        }
        "STEPS" => {
            let pitch = w / 10.0;
            for i in 0..10 {
                let high = h * (0.22 + 0.078 * (i + 1) as f32);
                let colour = if i < (level * 10.0).round() as i32 { lit(look, style, (i + 1) as f32 / 10.0) } else { track };
                p.rect(i as f32 * pitch + 1.5, h - high, (i + 1) as f32 * pitch - 1.5, h, 2.0, colour);
            }
        }
        "PILL" => {
            p.rect(0.0, 0.0, w, h, h / 2.0, track);
            // The whole pill lit and cut at the level, so its end is round only where the pill's is.
            if level > 0.0 {
                let cut = p.along(&[(0.0, on), (w * level, on), (w * level, faded(on, 0.0)), (w, faded(on, 0.0))]);
                p.rect(0.0, 0.0, w, h, h / 2.0, if level < 1.0 { cut } else { on.into() });
            }
        }
        _ => {
            let (from, to, y) = (9.0, w - 9.0, h / 2.0);
            let x = from + (to - from) * level;
            p.rect(from, y - 2.0, to, y + 2.0, 2.0, track);
            p.rect(from, y - 2.0, x, y + 2.0, 2.0, on);
            p.disc(x, y, if hot { 8.0 } else { 7.0 }, on);
        }
    }
    p.shapes()
}

// -------------------------------------------------------------------------------------------------- the visualiser

/// What was last heard, and the bars moving after it.
#[derive(Default)]
pub struct Sound {
    pub bands: Vec<f32>,
    pub peaks: Vec<f32>,
    pub rms: Vec<f32>,
    pub motion: Motion,
}

/// The visualiser in the style chosen in Noctorium, or as bars where it is off.
pub fn visualiser(look: &Look, style: &str, w: f32, h: f32, sound: &Sound, playing: bool) -> Vec<Shape> {
    let mut p = Painter::new(w, h);
    let (bars, caps) = (&sound.motion.bars, &sound.motion.caps);
    let (colour, quiet) = (look.accent, look.ink(0.14));
    let halved: Vec<f32> = bars.iter().step_by(2).copied().collect();
    // Few strengths rather than one to a bar, so that bars alike are one path.
    let step = |v: f32| (v * 12.0).round() / 12.0;
    if w < 4.0 || h < 4.0 || halved.len() < 2 {
        return Vec::new();
    }
    match style {
        "WAVE" => {
            let usable = h - 7.5;
            let mut points = Vec::new();
            for (i, pair) in halved.windows(2).enumerate() {
                for part in 0..8 {
                    let t = part as f32 / 8.0;
                    let ease = t * t * (3.0 - 2.0 * t);
                    points.push((w * (i as f32 + t) / (halved.len() - 1) as f32, h - 2.5 - usable * (pair[0] + (pair[1] - pair[0]) * ease)));
                }
            }
            points.push((w, h - 2.5 - usable * halved[halved.len() - 1]));
            let mut under = points.clone();
            under.extend([(w, h), (0.0, h)]);
            let top = points.iter().map(|p| p.1).fold(h, f32::min);
            let wash = p.down(&[(top, faded(colour, 0.45)), (h, faded(colour, 0.0))]);
            p.fill(&poly(&under, true), wash);
            let curve = poly(&points, false);
            p.stroke(&curve, faded(colour, 0.25), 7.5);
            p.stroke(&curve, colour, 2.5);
        }
        "MIRROR" => {
            let count = halved.len() * 2;
            let pitch = w / count as f32;
            p.rect(0.0, h / 2.0 - 0.5, w, h / 2.0 + 0.5, 0.0, quiet);
            for i in 0..count {
                let bar = if i < halved.len() { halved[halved.len() - 1 - i] } else { halved[i - halved.len()] };
                let (x, wide, tall) = ((i as f32 + 0.5) * pitch, (pitch - 2.0).max(1.0), (h * bar).max(2.0));
                p.rect(x - wide / 2.0, (h - tall) / 2.0, x + wide / 2.0, (h + tall) / 2.0, wide / 2.0, faded(colour, 0.55 + 0.45 * step(bar)));
            }
        }
        "DOTS" => {
            let across = w / halved.len() as f32;
            let rows = ((h / across.clamp(2.0, 9.0)) as usize).max(3);
            let high = h / rows as f32;
            // Row by row, each of one strength, then what is not lit.
            for lit in [true, false] {
                for row in 0..rows {
                    for (i, bar) in halved.iter().enumerate().filter(|(_, bar)| (row < (*bar * rows as f32).round() as usize) == lit) {
                        let _ = bar;
                        p.disc(across * (i as f32 + 0.5), h - high * (row as f32 + 0.5), across.min(high) * 0.34, if lit { faded(colour, 0.5 + 0.5 * row as f32 / rows as f32) } else { quiet });
                    }
                }
            }
        }
        "RING" => {
            let round: Vec<f32> = halved.iter().chain(halved.iter().rev()).copied().collect();
            let most = w.min(h) / 2.0;
            let inner = most * 0.52;
            let rays = round.len() * 2;
            let thick = (TAU * inner / rays as f32 * 0.5).clamp(1.0, 5.0);
            p.stroke(&circle(w / 2.0, h / 2.0, inner), quiet, 1.0);
            for ray in 0..rays {
                let here = round[ray / 2];
                let bar = if ray % 2 == 0 { here } else { (here + round[(ray / 2 + 1) % round.len()]) / 2.0 };
                let (sin, cos) = (TAU * ray as f32 / rays as f32 - TAU / 4.0).sin_cos();
                let reach = inner + (most - inner - thick) * bar + thick;
                let at = |r: f32| (w / 2.0 + cos * r, h / 2.0 + sin * r);
                p.stroke(&poly(&[at(inner), at(reach)], false), faded(colour, 0.5 + 0.5 * step(bar)), thick);
            }
        }
        "LEVEL_METER" => {
            let rows = sound.rms.len().clamp(1, 2);
            let high = ((h - 6.0) / rows as f32).min(28.0);
            let top = h / 2.0 - (high * rows as f32 + 6.0 * (rows - 1) as f32) / 2.0;
            for i in 0..rows {
                let y = top + i as f32 * (high + 6.0);
                let read = |list: &[f32]| if playing { list.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0) } else { 0.0 };
                p.rect(0.0, y, w, y + high, 3.0, quiet);
                p.rect(0.0, y, w * read(&sound.rms), y + high, 3.0, colour);
                let peak = w * read(&sound.peaks);
                if peak > 2.0 {
                    p.rect(peak - 2.0, y, peak, y + high, 0.0, look.text);
                }
            }
        }
        // Bars, and anything newer than this window.
        _ => {
            let pitch = w / bars.len() as f32;
            let wide = (pitch * 0.6).max(1.0);
            let cap_high = (wide * 0.5).clamp(1.5, 3.0);
            let usable = (h - cap_high * 2.5).max(1.0);
            let place = |i: usize| i as f32 * pitch + (pitch - wide) / 2.0;
            for (i, bar) in bars.iter().enumerate() {
                let tall = (usable * bar).max(wide);
                let top = h - tall;
                if *bar <= 0.01 {
                    p.rect(place(i), top, place(i) + wide, h, wide / 2.0, quiet);
                } else {
                    let strength = 0.55 + 0.45 * bar;
                    let head = faded(mix(colour, rgb(0xffffff), 0.3 * bar), strength);
                    let brush = p.down(&[(top, head), (h, faded(colour, 0.6 * strength))]);
                    p.rect(place(i), top, place(i) + wide, h, wide / 2.0, brush);
                }
            }
            for (i, (bar, cap)) in bars.iter().zip(caps).enumerate() {
                if *cap > bar + 0.02 {
                    let y = h - usable * cap - cap_high * 2.0;
                    p.rect(place(i), y, place(i) + wide, y + cap_high, cap_high / 2.0, faded(colour, 0.85));
                }
            }
        }
    }
    p.shapes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use noctorium_client::parts::Colours;

    #[test]
    fn every_seek_bar_and_volume_is_drawn_from_empty_to_full() {
        let look = Look::of(&Colours::default());
        let styles = ["MINIMAL", "MATERIAL", "WAVE", "SEGMENTS", "CAPSULE", "CLASSIC", "BARS", "BEADS", "NEON", "RULER", "LUNA", "SLIDER", "GRADIENT", "DOTTED", "THICK", "CASSETTE"];
        for style in styles {
            for fraction in [0.0, 0.004, 0.5, 1.0] {
                let song = Song { fraction, head: true, key: "yt:abc", duration_ms: 200_000, phase: 0.3, amplitude: 1.0, hot: fraction == 0.5 };
                let shapes = seek(&look, style, 400.0, 30.0, &song);
                assert!(!shapes.is_empty() && shapes.len() < 60, "{style} at {fraction}: {} paths", shapes.len());
                assert!(!shapes.iter().any(|s| s.path.contains("NaN") || s.path.contains("inf")), "{style} at {fraction}");
            }
        }
        for shape in ["CARD", "VERTICAL", "DIAL", "STEPS", "PILL"] {
            for level in [0.0, 0.5, 1.0] {
                assert!(!face(&look, "STUDIO", shape, 148.0, 148.0, level, false).is_empty(), "{shape} at {level}");
            }
        }
    }

    #[test]
    fn alike_shapes_are_one_path() {
        let look = Look::of(&Colours::default());
        let song = Song { fraction: 0.5, head: true, key: "", duration_ms: 0, phase: 0.0, amplitude: 0.0, hot: false };
        // The segments reached and those to come.
        assert_eq!(seek(&look, "SEGMENTS", 600.0, 30.0, &song).len(), 2);
    }
}
