//! The visualiser: what the music sounds like, moved and drawn as Base's `VisualiserMotion` and the Kotlin app do.

use crate::app::View;
use crate::look::mix;
use crate::seekbar::gradient;
use eframe::egui::{self, pos2, vec2, Color32, Rect, Shape, Stroke, Ui};
use noctorium_client::State;
use std::f32::consts::TAU;

const BARS: usize = 48;

/// What was last heard, and the bars moving after it.
#[derive(Default)]
pub struct Sound {
    pub bands: Vec<f32>,
    pub peaks: Vec<f32>,
    pub rms: Vec<f32>,
    motion: Motion,
}

/// Bars that rise at once and fall under gravity, each with a cap held above it a moment.
#[derive(Default)]
pub struct Motion {
    pub bars: Vec<f32>,
    pub caps: Vec<f32>,
    falling: Vec<f32>,
    cap_falling: Vec<f32>,
    held: Vec<f32>,
}

/// The measured bands as `count` heights: a Catmull-Rom curve through them, the treble lifted 3 dB a band.
pub fn spread(bands: &[f32], count: usize) -> Vec<f32> {
    if bands.is_empty() {
        return vec![0.0; count];
    }
    let tilted: Vec<f32> = bands.iter().enumerate().map(|(i, b)| if *b <= 0.0 { 0.0 } else { (b + 0.05 * i as f32).clamp(0.0, 1.0) }).collect();
    if tilted.len() == 1 || count < 2 {
        return vec![tilted.iter().sum::<f32>() / tilted.len() as f32; count];
    }
    let last = tilted.len() - 1;
    let at = |i: isize| tilted[i.clamp(0, last as isize) as usize];
    (0..count)
        .map(|j| {
            let x = (j * last) as f32 / (count - 1) as f32;
            let i = (x as usize).min(last - 1) as isize;
            let t = x - i as f32;
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            (0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)).clamp(0.0, 1.0)
        })
        .collect()
}

impl Motion {
    pub fn step(&mut self, bands: &[f32], seconds: f32, moving: bool) {
        for list in [&mut self.bars, &mut self.caps, &mut self.falling, &mut self.cap_falling, &mut self.held] {
            list.resize(BARS, 0.0);
        }
        let dt = seconds.clamp(0.0, 0.1);
        let rise = 1.0 - (-38.0 * dt).exp();
        for (i, wanted) in spread(bands, BARS).into_iter().enumerate() {
            if !moving || wanted >= self.bars[i] {
                self.falling[i] = 0.0;
                self.bars[i] = if moving { self.bars[i] + (wanted - self.bars[i]) * rise } else { wanted };
            } else {
                self.falling[i] += 7.0 * dt;
                self.bars[i] = wanted.max(self.bars[i] - self.falling[i] * dt);
            }
            if !moving || self.bars[i] >= self.caps[i] {
                self.caps[i] = self.bars[i];
                self.held[i] = 0.0;
                self.cap_falling[i] = 0.0;
            } else if self.held[i] < 0.45 {
                self.held[i] += dt;
            } else {
                self.cap_falling[i] += 2.2 * dt;
                self.caps[i] = self.bars[i].max(self.caps[i] - self.cap_falling[i] * dt);
            }
        }
    }
}

/// The visualiser in `rect`, in the style chosen in Noctorium, or as bars where it is off. Being drawn is what asks
/// Noctorium for the sound.
pub fn visualiser(ui: &Ui, view: &mut View, state: &State, rect: Rect) {
    let style = match state.settings.visualiser.as_str() {
        "" | "OFF" => "BARS",
        style => style,
    };
    view.wants_sound = if style == "LEVEL_METER" { "LEVELS" } else { "SPECTRUM" };
    let look = view.look;
    let sound = &mut view.sound;
    let playing = state.playback.status == "playing";
    let silent: &[f32] = &[];
    let (bands, dt) = (if playing { sound.bands.as_slice() } else { silent }, ui.input(|i| i.stable_dt));
    sound.motion.step(bands, dt, state.settings.animations);
    let (bars, caps) = (&sound.motion.bars, &sound.motion.caps);
    if playing || bars.iter().chain(caps).any(|b| *b > 0.002) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let (colour, quiet) = (look.accent, look.ink(0.14));
    let halved: Vec<f32> = bars.iter().step_by(2).copied().collect();
    match style {
        "WAVE" => {
            let usable = rect.height() - 7.5;
            // Sampled along the smooth curve between each pair, its fill a strip down to the foot.
            let mut points = Vec::new();
            for (i, pair) in halved.windows(2).enumerate() {
                for step in 0..8 {
                    let t = step as f32 / 8.0;
                    let ease = t * t * (3.0 - 2.0 * t);
                    let x = rect.left() + rect.width() * (i as f32 + t) / (halved.len() - 1) as f32;
                    points.push(pos2(x, rect.bottom() - 2.5 - usable * (pair[0] + (pair[1] - pair[0]) * ease)));
                }
            }
            points.push(pos2(rect.right(), rect.bottom() - 2.5 - usable * halved.last().copied().unwrap_or(0.0)));
            let mut under = egui::Mesh::default();
            for (i, point) in points.iter().enumerate() {
                under.colored_vertex(*point, colour.gamma_multiply(0.45));
                under.colored_vertex(pos2(point.x, rect.bottom()), Color32::TRANSPARENT);
                if i > 0 {
                    let n = i as u32 * 2;
                    under.add_triangle(n - 2, n - 1, n);
                    under.add_triangle(n - 1, n, n + 1);
                }
            }
            p.add(Shape::mesh(under));
            p.add(Shape::line(points.clone(), Stroke::new(7.5_f32, colour.gamma_multiply(0.25))));
            p.add(Shape::line(points, Stroke::new(2.5_f32, colour)));
        }
        "MIRROR" => {
            let count = halved.len() * 2;
            let pitch = rect.width() / count as f32;
            p.hline(rect.x_range(), rect.center().y, Stroke::new(1.0_f32, quiet));
            for i in 0..count {
                let bar = if i < halved.len() { halved[halved.len() - 1 - i] } else { halved[i - halved.len()] };
                let size = vec2((pitch - 2.0).max(1.0), (rect.height() * bar).max(2.0));
                let place = Rect::from_center_size(pos2(rect.left() + (i as f32 + 0.5) * pitch, rect.center().y), size);
                p.rect_filled(place, size.x / 2.0, colour.gamma_multiply(0.55 + 0.45 * bar));
            }
        }
        "DOTS" => {
            let across = rect.width() / halved.len() as f32;
            let rows = ((rect.height() / across.clamp(2.0, 9.0)) as usize).max(3);
            let step = rect.height() / rows as f32;
            for (i, bar) in halved.iter().enumerate() {
                let lit = (bar * rows as f32).round() as usize;
                for row in 0..rows {
                    let at = pos2(rect.left() + across * (i as f32 + 0.5), rect.bottom() - step * (row as f32 + 0.5));
                    p.circle_filled(at, across.min(step) * 0.34, if row < lit { colour.gamma_multiply(0.5 + 0.5 * row as f32 / rows as f32) } else { quiet });
                }
            }
        }
        "RING" => {
            let round: Vec<f32> = halved.iter().chain(halved.iter().rev()).copied().collect();
            let most = rect.width().min(rect.height()) / 2.0;
            let inner = most * 0.52;
            let rays = round.len() * 2;
            let thick = (TAU * inner / rays as f32 * 0.5).clamp(1.0, 5.0);
            p.circle_stroke(rect.center(), inner, Stroke::new(1.0_f32, quiet));
            for ray in 0..rays {
                let here = round[ray / 2];
                let bar = if ray % 2 == 0 { here } else { (here + round[(ray / 2 + 1) % round.len()]) / 2.0 };
                let turn = egui::Vec2::angled(TAU * ray as f32 / rays as f32 - TAU / 4.0);
                let reach = inner + (most - inner - thick) * bar + thick;
                p.line_segment([rect.center() + turn * inner, rect.center() + turn * reach], Stroke::new(thick, colour.gamma_multiply(0.5 + 0.5 * bar)));
            }
        }
        "LEVEL_METER" => {
            let rows = sound.rms.len().clamp(1, 2);
            let height = ((rect.height() - 6.0) / rows as f32).min(28.0);
            let top = rect.center().y - (height * rows as f32 + 6.0 * (rows - 1) as f32) / 2.0;
            for i in 0..rows {
                let well = Rect::from_min_size(pos2(rect.left(), top + i as f32 * (height + 6.0)), vec2(rect.width(), height));
                let read = |list: &[f32]| if playing { list.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0) } else { 0.0 };
                p.rect_filled(well, 3.0, quiet);
                p.rect_filled(Rect::from_min_size(well.min, vec2(well.width() * read(&sound.rms), height)), 3.0, colour);
                let peak = well.left() + well.width() * read(&sound.peaks);
                if peak > well.left() + 2.0 {
                    p.rect_filled(Rect::from_min_max(pos2(peak - 2.0, well.top()), pos2(peak, well.bottom())), 0.0, look.text);
                }
            }
        }
        // Bars, and anything newer than this window.
        _ => {
            let pitch = rect.width() / bars.len() as f32;
            let wide = (pitch * 0.6).max(1.0);
            let cap_high = (wide * 0.5).clamp(1.5, 3.0);
            let usable = (rect.height() - cap_high * 2.5).max(1.0);
            for (i, (bar, cap)) in bars.iter().zip(caps).enumerate() {
                let x = rect.left() + i as f32 * pitch + (pitch - wide) / 2.0;
                let tall = (usable * bar).max(wide);
                let place = Rect::from_min_max(pos2(x, rect.bottom() - tall), pos2(x + wide, rect.bottom()));
                if *bar <= 0.01 {
                    p.rect_filled(place, wide / 2.0, quiet);
                } else {
                    let strength = 0.55 + 0.45 * bar;
                    let head = mix(colour, Color32::WHITE, 0.3 * bar).gamma_multiply(strength);
                    p.rect_filled(Rect::from_min_size(place.min, vec2(wide, wide)), wide / 2.0, head);
                    gradient(&p, Rect::from_min_max(pos2(x, place.top() + wide / 2.0), place.max), head, colour.gamma_multiply(0.6 * strength), false);
                }
                if *cap > bar + 0.02 {
                    let y = rect.bottom() - usable * cap - cap_high * 2.0;
                    p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(wide, cap_high)), cap_high / 2.0, colour.gamma_multiply(0.85));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_rise_at_once_and_fall_after() {
        let mut motion = Motion::default();
        for _ in 0..20 {
            motion.step(&[0.5; 10], 0.016, true);
        }
        assert!(motion.bars[0] > 0.49, "risen: {}", motion.bars[0]);
        let cap = motion.caps[0];
        motion.step(&[], 0.016, true);
        assert!(motion.bars[0] > 0.45 && motion.bars[0] < cap && motion.caps[0] == cap, "falling, its cap held");
        for _ in 0..200 {
            motion.step(&[], 0.016, true);
        }
        assert_eq!((motion.bars[0], motion.caps[0]), (0.0, 0.0));
    }

    #[test]
    fn the_curve_goes_through_the_bands() {
        let curve = spread(&[0.2, 0.4, 0.6], 5);
        assert!((curve[0] - 0.2).abs() < 1e-4 && (curve[2] - 0.45).abs() < 1e-4 && (curve[4] - 0.7).abs() < 1e-4, "{curve:?}");
        assert_eq!(spread(&[], 3), [0.0; 3]);
    }
}
