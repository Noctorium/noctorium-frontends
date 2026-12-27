//! How the visualiser's bars move: Base's `VisualiserMotion`.

pub const BARS: usize = 48;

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
