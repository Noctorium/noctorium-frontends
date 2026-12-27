//! The numbers behind the seek bar's styles: Base's `SeekBar`, so the same song has the same bars everywhere.

use super::clock;
use crate::State;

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

/// Whether the style in force moves by itself while the music plays.
pub fn moves(state: &State) -> bool {
    state.settings.animations && matches!(state.settings.progress_bar_style.as_str(), "WAVE" | "NEON")
}

/// How far a cassette's reel is wound, for `share` of the tape on it: in layers, so by its root.
pub fn reel_radius(share: f32) -> f32 {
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
