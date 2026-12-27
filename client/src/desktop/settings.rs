//! Every setting the wire carries that is safe to change from a front-end, in groups and searchable. Each is a line in
//! [SETTINGS]: where its value sits in the settings part, and the command of WIRE.md that changes it. Signing in stays in
//! Noctorium's own window, so no password or cookie passes through a front-end.

use super::title_case;
use serde_json::{json, Value};

pub type Pairs = &'static [(&'static str, &'static str)];

pub enum Kind {
    /// On or off, sent as `on`.
    Switch,
    /// One of a list the settings part carries, by its pointer.
    From(&'static str),
    /// One of these names.
    Names(Pairs),
    /// One of these numbers, in the command's field.
    Numbers(&'static str, &'static [(i64, &'static str)]),
    /// Off is the first, on the second.
    Either(&'static str, &'static str),
    Slider(&'static str, f64, f64, f64, &'static str),
    /// A minute of the day.
    Clock,
    /// One with a shape of its own.
    Own(Own),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    Themes,
    Colours,
    SavedThemes,
    Looks,
    PlayerBar,
    BarButtons,
    Layouts,
    Hybrid,
    EmptyCache,
    Accounts,
    Version,
}

pub struct Setting {
    pub group: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// Its place in the settings part, as a JSON pointer. In one of `/more`'s looks, the whole look is sent back.
    pub at: &'static str,
    pub command: &'static str,
    pub kind: Kind,
}

const fn set(group: &'static str, title: &'static str, about: &'static str, at: &'static str, command: &'static str, kind: Kind) -> Setting {
    Setting { group, title, about, at, command, kind }
}

use Kind::*;

pub const LOOK: &str = "Look";
const PLAYER: &str = "Player";
const LYRICS: &str = "Lyrics";
const PLAYBACK: &str = "Playback";
const VOLUME: &str = "Volume";
const SEARCH: &str = "Home and search";
const STORAGE: &str = "Songs kept";
const ACCOUNTS: &str = "Accounts";
const ABOUT: &str = "About";
pub const GROUPS: [&str; 9] = [LOOK, PLAYER, LYRICS, PLAYBACK, VOLUME, SEARCH, STORAGE, ACCOUNTS, ABOUT];

pub const SETTINGS: &[Setting] = &[
    set(LOOK, "Theme", "", "/theme", "theme", Own(self::Own::Themes)),
    set(LOOK, "Accent", "The colour of what is chosen and playing.", "/accent", "accent", From("/accents")),
    set(LOOK, "Day and night", "One theme always, or one by day and one by night.", "/more/dayAndNight/mode", "dayAndNight", Names(&[("ONE", "One theme"), ("SYSTEM", "With the system"), ("CLOCK", "By the clock")])),
    set(LOOK, "Day starts", "When the day theme begins, by the clock.", "/more/dayAndNight/dayStarts", "dayAndNight", Clock),
    set(LOOK, "Night starts", "When the night theme begins, by the clock.", "/more/dayAndNight/nightStarts", "dayAndNight", Clock),
    set(LOOK, "Your own colours", "", "/colours", "customTheme", Own(self::Own::Colours)),
    set(LOOK, "Your themes", "", "/more/savedThemes", "themeUse", Own(self::Own::SavedThemes)),
    set(LOOK, "Whole looks", "Theme, player bar, layout and the rest, all at once.", "/more/looks", "lookUse", Own(self::Own::Looks)),
    set(LOOK, "Typeface", "The letters everywhere in Noctorium.", "/desktop/font", "font", From("/desktop/fonts")),
    set(LOOK, "Text size", "", "/desktop/textSize", "textSize", From("/desktop/textSizes")),
    set(LOOK, "Corners", "", "/desktop/corners", "corners", From("/desktop/cornerStyles")),
    set(LOOK, "Icons", "", "/iconSet", "iconSet", From("/iconSets")),
    set(LOOK, "Service badges", "How a song says which service it is from.", "/serviceBadgeStyle", "serviceBadgeStyle", From("/serviceBadgeStyles")),
    set(LOOK, "App icon", "", "/appIconStyle", "appIconStyle", From("/appIconStyles")),
    set(LOOK, "Animations", "Pages and controls move when they change.", "/animations", "animations", Switch),
    set(PLAYER, "Player bar", "", "/playerBarStyle", "playerBar", Own(self::Own::PlayerBar)),
    set(PLAYER, "Where the bar sits", "", "/desktop/barPosition", "barPosition", Names(&[("BOTTOM", "Bottom"), ("TOP", "Top")])),
    set(PLAYER, "Buttons on the bar", "", "/desktop/buttons", "playerButton", Own(self::Own::BarButtons)),
    set(PLAYER, "Seek bar", "", "/progressBarStyle", "seekBar", From("/progressBarStyles")),
    set(PLAYER, "Time shown", "", "/timeDisplay", "timeDisplay", Names(&[("TOTAL", "Total length"), ("REMAINING", "Time left")])),
    set(PLAYER, "Now playing", "", "/desktop/nowPlayingLayout", "nowPlayingLayout", Own(self::Own::Layouts)),
    set(PLAYER, "Visualiser", "", "/visualiser", "visualiser", From("/visualiserStyles")),
    set(PLAYER, "Like button", "", "/more/likeIcon", "likeIcon", Names(&[("HEART", "Heart"), ("STAR", "Star"), ("THUMB", "Thumb")])),
    set(PLAYER, "Button shape", "", "/more/buttonShape", "buttonShape", Names(&[("ROUND", "Round"), ("SQUARE", "Square"), ("PLAIN", "Plain")])),
    set(PLAYER, "Clock on the Taskbar", "The time at the end of the Taskbar player bar.", "/taskbarClock", "taskbarClock", Switch),
    set(LYRICS, "Lyrics size", "", "/more/lyrics/size", "lyricsLook", Names(&[("SMALL", "Small"), ("DEFAULT", "Default"), ("LARGE", "Large"), ("HUGE", "Huge")])),
    set(LYRICS, "Line spacing", "", "/more/lyrics/spacing", "lyricsLook", Names(&[("TIGHT", "Tight"), ("DEFAULT", "Default"), ("WIDE", "Wide")])),
    set(LYRICS, "The line being sung", "", "/more/lyrics/highlight", "lyricsLook", Names(&[("COLOUR", "Colour"), ("PILL", "Pill"), ("LARGER", "Larger"), ("WORDS", "Word by word")])),
    set(LYRICS, "Lyrics light", "A soft light round the line being sung.", "/more/lyrics/glow", "lyricsLook", Switch),
    set(LYRICS, "Dim the other lines", "", "/more/lyrics/dimOtherLines", "lyricsLook", Switch),
    set(PLAYBACK, "Autoplay", "Keep playing songs like these when the queue ends.", "/autoplay", "autoplay", Switch),
    set(PLAYBACK, "Autoplay from", "", "/autoplayFrom", "autoplayFrom", From("/autoplaySources")),
    set(PLAYBACK, "Avoid what played lately", "Autoplay leaves out songs you heard recently.", "/avoidRecent", "avoidRecent", Switch),
    set(PLAYBACK, "Keep the queue", "The queue is still there when Noctorium opens again.", "/keepQueue", "keepQueue", Switch),
    set(PLAYBACK, "A song from Home", "What plays after it.", "/homePlay", "homePlay", From("/homePlays")),
    set(PLAYBACK, "Radio", "How much of a radio is songs you already know.", "/radioMix", "radioMix", Numbers("percent", &[(0, "All new"), (25, "A quarter yours"), (50, "Half yours"), (75, "Mostly yours"), (100, "All yours")])),
    set(PLAYBACK, "Speed", "", "/playbackSpeed", "speed", Slider("value", 0.5, 2.0, 0.05, "×")),
    set(PLAYBACK, "Crossfade", "One song fades into the next.", "/crossfade", "crossfade", Slider("seconds", 0.0, 12.0, 1.0, " s")),
    set(PLAYBACK, "Sleep timer fades out over", "", "/sleepFade", "sleepFade", Numbers("seconds", &[(0, "Off"), (15, "15 s"), (30, "30 s"), (60, "60 s")])),
    set(PLAYBACK, "Turn the singing down", "For singing along yourself.", "/voiceDown", "voiceDown", Numbers("percent", &[(0, "Off"), (25, "25%"), (50, "50%"), (75, "75%"), (100, "100%")])),
    set(PLAYBACK, "Skip what is not music", "Intros, talk and silence in YouTube songs are skipped.", "/skipNonMusic", "skipNonMusic", Switch),
    set(PLAYBACK, "Engine", "What finds songs: yt-dlp, or Noctorium's own, which is faster on YouTube and falls back to the original.", "/noctoriumEngine", "noctoriumEngine", Either("Original engine", "Noctorium engine")),
    set(PLAYBACK, "Player", "What plays them: mpv, or Noctorium's own, which has no equaliser, booster, speed, crossfade or visualiser yet. From the next song.", "/noctoriumPlayer", "noctoriumPlayer", Either("Standard player", "Noctorium player")),
    set(VOLUME, "Volume pop-out", "", "/more/volume/shape", "volumeLook", Names(&[("CARD", "Card"), ("VERTICAL", "Vertical"), ("DIAL", "Dial"), ("STEPS", "Steps"), ("PILL", "Pill"), ("NUMBER", "Big number")])),
    set(VOLUME, "Pop-out theme", "", "/more/volume/style", "volumeLook", Names(&[("THEME", "Follow the theme"), ("GLASS", "Liquid glass"), ("NEON", "Neon"), ("RETRO", "Retro"), ("STUDIO", "Studio"), ("PAPER", "Paper"), ("COVER", "Cover colours"), ("TERMINAL", "Terminal")])),
    set(VOLUME, "How the volume opens", "", "/more/volume/opens", "volumeLook", Names(&[("CLICK", "On click"), ("HOVER", "On pointing"), ("INLINE", "Always beside the speaker")])),
    set(VOLUME, "Percentage in the pop-out", "", "/more/volume/percentage", "volumeLook", Switch),
    set(VOLUME, "Mute in the pop-out", "Always there while it is muted.", "/more/volume/mute", "volumeLook", Switch),
    set(VOLUME, "Boost in the pop-out", "Always there while it is on.", "/more/volume/boost", "volumeLook", Switch),
    set(VOLUME, "Speed in the pop-out", "", "/more/volume/speed", "volumeLook", Switch),
    set(VOLUME, "25, 50, 75 and 100% in the pop-out", "", "/more/volume/quickLevels", "volumeLook", Switch),
    set(VOLUME, "Scroll over the speaker", "The mouse wheel over the speaker turns it up and down.", "/more/volume/scroll", "volumeLook", Switch),
    set(VOLUME, "One notch moves it", "", "/more/volume/step", "volumeLook", Numbers("step", &[(1, "1%"), (2, "2%"), (5, "5%"), (10, "10%")])),
    set(SEARCH, "Home", "", "/homeLayout", "homeLayout", From("/homeLayouts")),
    set(SEARCH, "Settings button", "", "/settingsButton", "settingsButton", Names(&[("home", "On Home"), ("toolbar", "In the sidebar")])),
    set(SEARCH, "Services in Hybrid search", "", "/hybridSearch", "hybridSearch", Own(self::Own::Hybrid)),
    set(SEARCH, "Play links pasted into Search", "", "/playLinksFromSearch", "playLinksFromSearch", Switch),
    set(SEARCH, "Discover weekly", "A playlist of new songs for you, every week.", "/discoverWeekly", "discoverWeekly", Switch),
    set(STORAGE, "Keep songs as they play", "Playing one again starts at once, and works with no internet.", "/songCache", "songCache", Switch),
    set(STORAGE, "Hold at most", "The songs played longest ago make room first.", "/songCacheMb", "songCacheSize", Numbers("mb", &[(256, "256 MB"), (512, "512 MB"), (1024, "1 GB"), (2048, "2 GB"), (4096, "4 GB")])),
    set(STORAGE, "Empty it", "Forgets every song kept as it played. Downloads stay.", "", "songCacheClear", Own(self::Own::EmptyCache)),
    set(ACCOUNTS, "Signed in", "", "", "showWindow", Own(self::Own::Accounts)),
    set(ACCOUNTS, "Discord", "Shows what you are playing on your Discord profile.", "/discord", "discord", Switch),
    set(ACCOUNTS, "YouTube history", "Songs you play here count in YouTube Music, so its mixes learn from them.", "/youtubeHistory", "youtubeHistory", Switch),
    set(ACCOUNTS, "Noctorium Connect", "Play on, and be controlled by, your other devices on this network.", "/connectEnabled", "connect", Switch),
    set(ABOUT, "Version", "", "/version", "checkUpdates", Own(self::Own::Version)),
];

/// The command that makes `setting` be `value`, in the settings part `raw`.
pub fn change(setting: &Setting, raw: &Value, value: Value) -> Value {
    // One of /more's looks goes back whole, with one thing in it changed.
    let nested = setting.at.strip_prefix("/more/").and_then(|p| p.split_once('/'));
    if let Some((look, key)) = nested {
        let mut whole = raw["more"][look].clone();
        whole[key] = value;
        return json!({ "look": whole });
    }
    let field = match &setting.kind {
        Switch | Either(..) => "on",
        Numbers(field, _) | Slider(field, ..) => field,
        _ if setting.command == "autoplayFrom" => "source",
        _ if setting.command == "settingsButton" => "placement",
        _ => "name",
    };
    json!({ field: value })
}

pub fn wanted(setting: &Setting, words: &str) -> bool {
    let text = format!("{} {} {}", setting.group, setting.title, setting.about).to_lowercase();
    words.to_lowercase().split_whitespace().all(|w| text.contains(w))
}

/// What can be chosen for `setting`: each value, its name, and what it is where the wire says.
pub fn options(setting: &Setting, raw: &Value) -> Vec<(Value, String, Option<String>)> {
    match &setting.kind {
        From(list) => raw
            .pointer(list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|item| {
                let name = item.as_str().or(item["name"].as_str()).unwrap_or_default();
                (json!(name), item["title"].as_str().map_or_else(|| title_case(name), str::to_string), item["description"].as_str().map(str::to_string))
            })
            .collect(),
        Names(names) => names.iter().map(|(name, title)| (json!(name), title.to_string(), None)).collect(),
        Numbers(_, numbers) => numbers.iter().map(|(n, title)| (json!(n), title.to_string(), None)).collect(),
        Either(off, on) => vec![(json!(false), off.to_string(), None), (json!(true), on.to_string(), None)],
        _ => Vec::new(),
    }
}

/// Whether the player bar has the button `name`: all but Stop, until one is turned on or off.
pub fn bar_has(raw: &Value, name: &str) -> bool {
    let listed = |list: &str| raw["desktop"][list].as_array().is_some_and(|l| l.iter().any(|n| n.as_str() == Some(name)));
    !listed("hiddenButtons") && (name != "STOP" || listed("shownButtons"))
}

/// The colours of a theme of one's own, by the wire's names.
pub const PARTS: [(&str, &str); 6] = [("background", "Background"), ("panel", "Panels"), ("card", "Cards"), ("text", "Text"), ("subtext", "Quiet text"), ("accent", "Accent")];

/// Who is signed in where: the service, whether, and as whom.
pub fn accounts(raw: &Value, account: &Value) -> Vec<(&'static str, bool, String)> {
    let status = |key: &str| raw[key]["status"].as_str() == Some("connected");
    let is = |key: &str, field: &str| raw[key][field].as_bool().unwrap_or(false);
    let said = |key: &str, field: &str| raw[key][field].as_str().unwrap_or_default().to_string();
    vec![
        ("Noctorium", account["signedIn"].as_bool().unwrap_or(false), account["name"].as_str().or(account["email"].as_str()).unwrap_or_default().to_string()),
        ("YouTube Music", status("youtube"), raw["youtubeChannel"].as_str().unwrap_or_default().to_string()),
        ("SoundCloud", status("soundcloud"), raw["soundCloudUsername"].as_str().unwrap_or_default().to_string()),
        ("Spotify", is("spotify", "connected"), said("spotify", "account")),
        ("Bandcamp", !said("bandcamp", "username").is_empty(), said("bandcamp", "username")),
        ("Apple Music", is("appleMusic", "connected"), String::new()),
        ("Deezer", is("deezer", "found"), said("deezer", "name")),
        ("Tidal", is("tidal", "connected"), said("tidal", "account")),
        ("Last.fm", status("lastfm"), said("lastfm", "username")),
        ("Libre.fm", status("librefm"), said("librefm", "username")),
        ("ListenBrainz", status("listenbrainz"), said("listenbrainz", "username")),
    ]
}

pub fn clock(minute: i64) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

pub fn minute_of(text: &str) -> Option<i64> {
    let (hour, minute) = text.trim().split_once(':')?;
    let (hour, minute) = (hour.parse::<i64>().ok()?, minute.parse::<i64>().ok()?);
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some(hour * 60 + minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_the_command_the_wire_has_for_it() {
        let raw = json!({ "more": { "lyrics": { "size": "DEFAULT", "glow": false } } });
        let named = |title: &str| SETTINGS.iter().find(|s| s.title == title).unwrap();
        assert_eq!(change(named("Autoplay"), &raw, json!(true)), json!({ "on": true }));
        assert_eq!(change(named("Autoplay from"), &raw, json!("X")), json!({ "source": "X" }));
        assert_eq!(change(named("Hold at most"), &raw, json!(512)), json!({ "mb": 512 }));
        assert_eq!(change(named("Engine"), &raw, json!(true)), json!({ "on": true }));
        assert_eq!(change(named("Lyrics light"), &raw, json!(true)), json!({ "look": { "size": "DEFAULT", "glow": true } }), "the rest of the look stays");
    }

    #[test]
    fn settings_are_found_by_what_they_do_and_named_once() {
        assert!(SETTINGS.iter().any(|s| s.title == "Crossfade" && wanted(s, "fades next")));
        assert!(!SETTINGS.iter().any(|s| wanted(s, "zebra")));
        let mut names: Vec<_> = SETTINGS.iter().map(|s| s.title).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), SETTINGS.len());
        assert!(SETTINGS.iter().all(|s| GROUPS.contains(&s.group)));
    }

    #[test]
    fn a_time_of_day_is_read_as_it_is_written() {
        assert_eq!(clock(425), "07:05");
        assert_eq!(minute_of("20:30"), Some(1230));
        assert_eq!(minute_of("25:00"), None);
    }
}
