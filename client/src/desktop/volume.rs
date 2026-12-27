//! How the volume is shown (Base's `VolumeLook`, from the settings part's `more.volume`), and its sums.

use crate::State;
use serde_json::Value;

/// How the volume is shown, as the wire says it.
pub struct VolumeLook<'a> {
    pub shape: &'a str,
    pub style: &'a str,
    pub opens: &'a str,
    pub percentage: bool,
    pub mute: bool,
    pub boost: bool,
    pub speed: bool,
    pub quick: bool,
    pub scroll: bool,
    pub step: i32,
}

pub fn volume_look(state: &State) -> VolumeLook<'_> {
    static NONE: Value = Value::Null;
    let from = state.raw.get("settings").map_or(&NONE, |s| &s["more"]["volume"]);
    let flag = |name: &str, usual: bool| from[name].as_bool().unwrap_or(usual);
    VolumeLook {
        shape: from["shape"].as_str().unwrap_or("CARD"),
        style: from["style"].as_str().unwrap_or("THEME"),
        opens: from["opens"].as_str().unwrap_or("CLICK"),
        percentage: flag("percentage", true),
        mute: flag("mute", true),
        boost: flag("boost", true),
        speed: flag("speed", false),
        quick: flag("quickLevels", false),
        scroll: flag("scroll", true),
        step: from["step"].as_i64().unwrap_or(5).clamp(1, 10) as i32,
    }
}

/// `volume` moved by `notches` of `step` percent, landing on whole steps.
pub fn stepped(volume: f32, step: i32, notches: i32) -> f32 {
    (((volume.clamp(0.0, 1.0) * 100.0).round() as i32 + notches * step).clamp(0, 100)) as f32 / 100.0
}

/// Where the dial starts, and how far round it goes, in degrees.
pub const DIAL_FROM: f32 = 135.0;
pub const DIAL_ROUND: f32 = 270.0;

/// Where on the dial a point `x`, `y` from its middle is, the gap at its foot belonging to the nearer end.
pub fn turned(x: f32, y: f32) -> f32 {
    let round = (y.atan2(x).to_degrees() - DIAL_FROM).rem_euclid(360.0);
    if round <= DIAL_ROUND { round / DIAL_ROUND } else if round < DIAL_ROUND + 45.0 { 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_moves_in_whole_steps() {
        assert_eq!(stepped(0.72, 5, 1), 0.77);
        assert_eq!(stepped(0.98, 5, 1), 1.0);
        assert_eq!(stepped(0.02, 5, -1), 0.0);
    }

    #[test]
    fn the_dial_is_read_from_its_angle() {
        assert_eq!(turned(-1.0, 1.0), 0.0);
        assert!((turned(0.0, -1.0) - 0.5).abs() < 0.001);
        assert!((turned(1.0, 1.0) - 1.0).abs() < 0.001);
        // Under the middle, on either side of the gap.
        assert_eq!(turned(0.1, 1.0), 1.0);
        assert_eq!(turned(-0.1, 1.0), 0.0);
    }
}
