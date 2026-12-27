//! The player bar, apart from its drawing: how tall each layout is and which buttons it has.

use crate::State;

/// How far a lifted bar is from the window's edge.
pub const INSET: f32 = 12.0;

/// How much of the window's height the bar in force takes.
pub fn height(state: &State) -> f32 {
    match state.settings.player_bar_style.as_str() {
        "STACKED" => 100.0,
        "CENTERED" => 88.0,
        "SLIM" | "SLIM_LEFT" => 58.0,
        "SPOTLIGHT" => 120.0,
        "FLOATING" => 64.0 + INSET * 2.0,
        "ISLAND" => 52.0 + INSET,
        "DISPLAY" => 76.0,
        "TASKBAR" => 52.0,
        "TOOLBAR" | "TOOLBAR_2" => 60.0,
        _ => 74.0,
    }
}

/// Whether the bar lies over the page, which runs on beneath it.
pub fn floats(state: &State) -> bool {
    matches!(state.settings.player_bar_style.as_str(), "FLOATING" | "ISLAND")
}

/// The buttons showing something under way, which stay whatever was put away.
pub fn in_use(state: &State) -> Vec<&'static str> {
    let mut used = Vec::new();
    if !matches!(state.playback.sleep.kind.as_str(), "" | "off") {
        used.push("SLEEP_TIMER");
    }
    if state.connect.target.is_some() || state.connect.controlled_by.is_some() {
        used.push("DEVICES");
    }
    if (state.settings.playback_speed - 1.0).abs() > 0.001 && state.settings.playback_speed > 0.0 {
        used.push("SPEED");
    }
    used
}

/// What a bar has of the buttons that can be put away: the Kotlin app's `playerBarButtons`.
pub fn buttons(state: &State, style: &str, narrow: bool, tight: bool) -> Vec<&'static str> {
    const ALL: [&str; 10] = ["SHUFFLE", "REPEAT", "LIKE", "LYRICS", "QUEUE", "SLEEP_TIMER", "VOLUME", "SPEED", "DEVICES", "STOP"];
    let used = in_use(state);
    let desktop = &state.settings.desktop;
    let listed = |list: &[String], b: &str| list.iter().any(|n| n == b);
    ALL.into_iter()
        .filter(|b| {
            let using = used.contains(b);
            let has = match *b {
                "STOP" if style != "TOOLBAR" => listed(&desktop.shown_buttons, b),
                _ => true,
            };
            let room = match (style, *b) {
                ("STACKED", "LYRICS") => false,
                ("STACKED", "VOLUME" | "SPEED") => !narrow,
                ("CENTERED" | "SLIM" | "SLIM_LEFT" | "SPOTLIGHT", "LYRICS") => !narrow,
                ("INLINE" | "FLOATING" | "DISPLAY", "LYRICS") => !narrow && !tight,
                ("INLINE" | "FLOATING" | "DISPLAY" | "TOOLBAR_2", "SHUFFLE" | "REPEAT" | "SLEEP_TIMER" | "SPEED") => !tight || using,
                ("ISLAND", b) => matches!(b, "SPEED" | "VOLUME") || (using && matches!(b, "SLEEP_TIMER" | "DEVICES")),
                ("TASKBAR", "LYRICS" | "QUEUE") => !narrow,
                ("TOOLBAR", "SHUFFLE" | "REPEAT") => !tight,
                ("TOOLBAR", b) => matches!(b, "STOP" | "VOLUME") || (using && matches!(b, "SLEEP_TIMER" | "DEVICES" | "SPEED")),
                ("TOOLBAR_2", "LYRICS" | "QUEUE") => !narrow && !tight,
                _ => true,
            };
            has && room && (using || !listed(&desktop.hidden_buttons, b))
        })
        .collect()
}

/// The layouts to choose from, for Settings: each with its name.
pub const STYLES: [(&str, &str); 12] = [
    ("INLINE", "Inline"),
    ("STACKED", "Stacked"),
    ("CENTERED", "Centred"),
    ("SLIM", "Slim"),
    ("SLIM_LEFT", "Slim left"),
    ("SPOTLIGHT", "Spotlight"),
    ("FLOATING", "Floating"),
    ("ISLAND", "Island"),
    ("DISPLAY", "Display"),
    ("TASKBAR", "Taskbar"),
    ("TOOLBAR", "Toolbar"),
    ("TOOLBAR_2", "Toolbar 2"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_in_use_stays_on_the_bar() {
        let mut state = State::default();
        state.settings.playback_speed = 1.0;
        state.settings.desktop.hidden_buttons = vec!["SLEEP_TIMER".into(), "REPEAT".into()];
        let shown = buttons(&state, "INLINE", false, false);
        assert!(shown.contains(&"LYRICS") && !shown.contains(&"SLEEP_TIMER") && !shown.contains(&"REPEAT") && !shown.contains(&"STOP"));
        state.playback.sleep.kind = "minutes".into();
        let tight = buttons(&state, "INLINE", true, true);
        assert!(tight.contains(&"SLEEP_TIMER") && !tight.contains(&"SHUFFLE") && !tight.contains(&"LYRICS"));
        assert_eq!(buttons(&state, "ISLAND", false, false), ["SLEEP_TIMER", "VOLUME", "SPEED"]);
        assert!(buttons(&state, "TOOLBAR", false, false).contains(&"STOP"), "Stop is part of the Toolbar");
    }
}
