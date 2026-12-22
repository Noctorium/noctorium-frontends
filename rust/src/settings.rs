//! Settings, inside this window: every one the wire carries that is safe to change from here, in groups and searchable.
//! Each is a line in [SETTINGS]: where its value sits in the settings part, and the command of WIRE.md that changes it.
//! Signing in stays in Noctorium's own window, so no password or cookie passes through here.

use crate::app::{labelled, View};
use crate::look::{self, Look};
use crate::pages::title_case;
use crate::widgets::{chip, primary, secondary, title};
use crate::{bars, now};
use eframe::egui::{self, vec2, Align, Layout, RichText, Sense, Stroke, Ui};
use noctorium_client::State;
use serde_json::{json, Value};

type Pairs = &'static [(&'static str, &'static str)];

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
    Own(fn(&mut Ui, &mut View, &State, &Value)),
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

const LOOK: &str = "Look";
const PLAYER: &str = "Player";
const LYRICS: &str = "Lyrics";
const PLAYBACK: &str = "Playback";
const VOLUME: &str = "Volume";
const SEARCH: &str = "Home and search";
const STORAGE: &str = "Songs kept";
const ACCOUNTS: &str = "Accounts";
const ABOUT: &str = "About";
const GROUPS: [&str; 9] = [LOOK, PLAYER, LYRICS, PLAYBACK, VOLUME, SEARCH, STORAGE, ACCOUNTS, ABOUT];

pub const SETTINGS: &[Setting] = &[
    set(LOOK, "Theme", "", "/theme", "theme", Own(themes)),
    set(LOOK, "Accent", "The colour of what is chosen and playing.", "/accent", "accent", From("/accents")),
    set(LOOK, "Day and night", "One theme always, or one by day and one by night.", "/more/dayAndNight/mode", "dayAndNight", Names(&[("ONE", "One theme"), ("SYSTEM", "With the system"), ("CLOCK", "By the clock")])),
    set(LOOK, "Day starts", "When the day theme begins, by the clock.", "/more/dayAndNight/dayStarts", "dayAndNight", Clock),
    set(LOOK, "Night starts", "When the night theme begins, by the clock.", "/more/dayAndNight/nightStarts", "dayAndNight", Clock),
    set(LOOK, "Your own colours", "", "/colours", "customTheme", Own(own_colours)),
    set(LOOK, "Your themes", "", "/more/savedThemes", "themeUse", Own(own_themes)),
    set(LOOK, "Whole looks", "Theme, player bar, layout and the rest, all at once.", "/more/looks", "lookUse", Own(looks)),
    set(LOOK, "Typeface", "The letters everywhere in Noctorium.", "/desktop/font", "font", From("/desktop/fonts")),
    set(LOOK, "Text size", "", "/desktop/textSize", "textSize", From("/desktop/textSizes")),
    set(LOOK, "Corners", "", "/desktop/corners", "corners", From("/desktop/cornerStyles")),
    set(LOOK, "Icons", "", "/iconSet", "iconSet", From("/iconSets")),
    set(LOOK, "Service badges", "How a song says which service it is from.", "/serviceBadgeStyle", "serviceBadgeStyle", From("/serviceBadgeStyles")),
    set(LOOK, "App icon", "", "/appIconStyle", "appIconStyle", From("/appIconStyles")),
    set(LOOK, "Animations", "Pages and controls move when they change.", "/animations", "animations", Switch),
    set(PLAYER, "Player bar", "", "/playerBarStyle", "playerBar", Own(player_bar)),
    set(PLAYER, "Where the bar sits", "", "/desktop/barPosition", "barPosition", Names(&[("BOTTOM", "Bottom"), ("TOP", "Top")])),
    set(PLAYER, "Buttons on the bar", "", "/desktop/buttons", "playerButton", Own(bar_buttons)),
    set(PLAYER, "Seek bar", "", "/progressBarStyle", "seekBar", From("/progressBarStyles")),
    set(PLAYER, "Time shown", "", "/timeDisplay", "timeDisplay", Names(&[("TOTAL", "Total length"), ("REMAINING", "Time left")])),
    set(PLAYER, "Now playing", "", "/desktop/nowPlayingLayout", "nowPlayingLayout", Own(layouts)),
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
    set(SEARCH, "Services in Hybrid search", "", "/hybridSearch", "hybridSearch", Own(hybrid)),
    set(SEARCH, "Play links pasted into Search", "", "/playLinksFromSearch", "playLinksFromSearch", Switch),
    set(SEARCH, "Discover weekly", "A playlist of new songs for you, every week.", "/discoverWeekly", "discoverWeekly", Switch),
    set(STORAGE, "Keep songs as they play", "Playing one again starts at once, and works with no internet.", "/songCache", "songCache", Switch),
    set(STORAGE, "Hold at most", "The songs played longest ago make room first.", "/songCacheMb", "songCacheSize", Numbers("mb", &[(256, "256 MB"), (512, "512 MB"), (1024, "1 GB"), (2048, "2 GB"), (4096, "4 GB")])),
    set(STORAGE, "Empty it", "Forgets every song kept as it played. Downloads stay.", "", "songCacheClear", Own(empty_cache)),
    set(ACCOUNTS, "Signed in", "", "", "showWindow", Own(accounts)),
    set(ACCOUNTS, "Discord", "Shows what you are playing on your Discord profile.", "/discord", "discord", Switch),
    set(ACCOUNTS, "YouTube history", "Songs you play here count in YouTube Music, so its mixes learn from them.", "/youtubeHistory", "youtubeHistory", Switch),
    set(ACCOUNTS, "Noctorium Connect", "Play on, and be controlled by, your other devices on this network.", "/connectEnabled", "connect", Switch),
    set(ABOUT, "Version", "", "/version", "checkUpdates", Own(version)),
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

fn wanted(setting: &Setting, words: &str) -> bool {
    let text = format!("{} {} {}", setting.group, setting.title, setting.about).to_lowercase();
    words.to_lowercase().split_whitespace().all(|w| text.contains(w))
}

pub fn show(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    title(ui, &look, "Settings");
    let raw = state.raw.get("settings").cloned().unwrap_or(Value::Null);
    ui.add(egui::TextEdit::singleline(&mut view.settings_words).hint_text("Search the settings").desired_width(420.0).margin(vec2(14.0, 10.0)));
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for group in GROUPS {
            if chip(ui, &look, group, view.settings_words.is_empty() && view.settings_group == group).clicked() {
                view.settings_group = group;
                view.settings_words.clear();
            }
        }
    });
    ui.add_space(18.0);
    let words = view.settings_words.trim().to_string();
    let group = if view.settings_group.is_empty() { LOOK } else { view.settings_group };
    let mut any = false;
    for setting in SETTINGS.iter().filter(|s| if words.is_empty() { s.group == group } else { wanted(s, &words) }) {
        // An older Noctorium does not send every one of them.
        if !setting.at.is_empty() && raw.pointer(setting.at).is_none() {
            continue;
        }
        any = true;
        ui.push_id(setting.title, |ui| row(ui, view, state, &raw, setting));
    }
    if !any {
        ui.label(RichText::new(format!("No setting here is called “{words}”. Noctorium's own Settings may have it.")).color(look.subtext));
        ui.add_space(12.0);
    }
    ui.add_space(8.0);
    if secondary(ui, &look, "Open Noctorium's own Settings").clicked() {
        view.send("showWindow", json!({ "page": "settings" }));
    }
}

fn row(ui: &mut Ui, view: &mut View, state: &State, raw: &Value, setting: &Setting) {
    let look = view.look;
    egui::Frame::new().fill(look.card).corner_radius(look::radius(14.0)).inner_margin(14).show(ui, |ui| {
        ui.set_width((ui.available_width()).min(820.0));
        let now = raw.pointer(setting.at).cloned().unwrap_or(Value::Null);
        let mut to = None;
        ui.horizontal(|ui| {
            let beside = matches!(setting.kind, Switch | Slider(..) | Clock);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - if beside { 260.0 } else { 0.0 });
                ui.label(RichText::new(setting.title).font(look::semibold(14.0)).color(look.text));
                if !setting.about.is_empty() {
                    ui.label(RichText::new(setting.about).font(look::regular(12.0)).color(look.subtext));
                }
            });
            if beside {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| to = control(ui, &look, setting, &now));
            }
        });
        match &setting.kind {
            Own(draw) => {
                ui.add_space(8.0);
                draw(ui, view, state, raw);
            }
            Switch | Slider(..) | Clock => {}
            _ => {
                ui.add_space(8.0);
                to = chosen(ui, &look, setting, raw, &now);
            }
        }
        if let Some(value) = to {
            view.send(setting.command, change(setting, raw, value));
        }
    });
    ui.add_space(10.0);
}

/// The control beside a setting's name, and what it was set to.
fn control(ui: &mut Ui, look: &Look, setting: &Setting, now: &Value) -> Option<Value> {
    match setting.kind {
        Switch => {
            let on = now.as_bool().unwrap_or(false);
            switch(ui, look, on, setting.title).then(|| json!(!on))
        }
        Slider(_, least, most, step, unit) => {
            // Its own while it is dragged; Noctorium's otherwise.
            let id = ui.id().with("dragged");
            let mut value = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(now.as_f64().unwrap_or(least));
            let slider = ui.add(egui::Slider::new(&mut value, least..=most).step_by(step).fixed_decimals(if step >= 1.0 { 0 } else { 2 }).suffix(unit));
            labelled(&slider, setting.title);
            if slider.dragged() {
                ui.data_mut(|d| d.insert_temp(id, value));
                return None;
            }
            let done = slider.drag_stopped() || slider.changed();
            ui.data_mut(|d| d.remove::<f64>(id));
            done.then(|| if step >= 1.0 { json!(value as i64) } else { json!(value) })
        }
        Clock => {
            let mut minute = now.as_i64().unwrap_or(0);
            let drag = egui::DragValue::new(&mut minute)
                .range(0..=1439)
                .speed(5.0)
                .custom_formatter(|m, _| clock(m as i64))
                .custom_parser(|text| minute_of(text).map(|m| m as f64));
            let response = ui.add(drag);
            labelled(&response, setting.title);
            response.changed().then(|| json!(minute))
        }
        _ => None,
    }
}

fn clock(minute: i64) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

fn minute_of(text: &str) -> Option<i64> {
    let (hour, minute) = text.trim().split_once(':')?;
    let (hour, minute) = (hour.parse::<i64>().ok()?, minute.parse::<i64>().ok()?);
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some(hour * 60 + minute)
}

/// The chips of a setting chosen among a few, and which was pressed.
fn chosen(ui: &mut Ui, look: &Look, setting: &Setting, raw: &Value, now: &Value) -> Option<Value> {
    let options: Vec<(Value, String, Option<String>)> = match &setting.kind {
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
    };
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (value, title, about) in options {
            let mut response = chip(ui, look, &title, value == *now);
            if let Some(about) = about {
                response = response.on_hover_text(about);
            }
            if response.clicked() && value != *now {
                to = Some(value);
            }
        }
    });
    to
}

/// A switch, as the app draws one. True when it was pressed.
pub fn switch(ui: &mut Ui, look: &Look, on: bool, name: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name));
    let along = ui.ctx().animate_bool(response.id, on);
    ui.painter().rect_filled(rect, 12.0, look::mix(look.panel, look.accent, along));
    ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0_f32, if response.has_focus() { look.text } else { look.line }), egui::StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, along);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 8.0, look::mix(look.subtext, look.on_accent, along));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A line of text kept while it is written, with a button that hands it over and empties it.
fn written(ui: &mut Ui, look: &Look, name: &str, hint: &str, button: &str) -> Option<String> {
    let id = ui.id().with(name);
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let mut given = None;
    ui.horizontal(|ui| {
        let field = ui.add(egui::TextEdit::singleline(&mut text).hint_text(hint).desired_width(260.0).margin(vec2(10.0, 7.0)));
        labelled(&field, name);
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (secondary(ui, look, button).clicked() || entered) && !text.trim().is_empty() {
            given = Some(std::mem::take(&mut text).trim().to_string());
        }
    });
    ui.data_mut(|d| d.insert_temp(id, text));
    given
}

// ------------------------------------------------------------------------------------- those with a shape of their own

fn themes(ui: &mut Ui, view: &mut View, state: &State, raw: &Value) {
    let look = view.look;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        for theme in raw["themes"].as_array().into_iter().flatten() {
            let name = theme["name"].as_str().unwrap_or_default();
            if crate::pages::swatch(ui, &look, theme, state.settings.theme == name).clicked() {
                view.send("theme", json!({ "name": name }));
            }
        }
    });
}

const PARTS: [(&str, &str); 6] = [("background", "Background"), ("panel", "Panels"), ("card", "Cards"), ("text", "Text"), ("subtext", "Quiet text"), ("accent", "Accent")];

fn own_colours(ui: &mut Ui, view: &mut View, _state: &State, raw: &Value) {
    let look = view.look;
    let now = |part: &str| look::hex(raw["colours"][part].as_str().unwrap_or_default(), look.card);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (part, name) in PARTS {
            let id = ui.id().with(part);
            let mut colour = ui.data(|d| d.get_temp::<egui::Color32>(id)).unwrap_or(now(part));
            let response = ui.color_edit_button_srgba(&mut colour);
            labelled(&response, name);
            ui.label(RichText::new(name).font(look::regular(12.0)).color(look.subtext));
            if response.changed() {
                ui.data_mut(|d| d.insert_temp(id, colour));
            } else if colour != now(part) && !ui.input(|i| i.pointer.any_down()) {
                // Sent once the picker is let go of, not at every step of the drag.
                let hex = |c: egui::Color32| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
                let mut whole = serde_json::Map::new();
                for (other, _) in PARTS {
                    whole.insert(other.into(), json!(hex(if other == part { colour } else { now(other) })));
                }
                view.send("customTheme", Value::Object(whole));
                ui.data_mut(|d| d.remove::<egui::Color32>(id));
            } else {
                ui.data_mut(|d| d.remove::<egui::Color32>(id));
            }
        }
    });
}

fn own_themes(ui: &mut Ui, view: &mut View, _state: &State, raw: &Value) {
    let look = view.look;
    for theme in raw["more"]["savedThemes"].as_array().into_iter().flatten() {
        let name = theme["name"].as_str().unwrap_or_default();
        ui.horizontal(|ui| {
            if chip(ui, &look, name, false).clicked() {
                view.send("themeUse", json!({ "name": name }));
            }
            if secondary(ui, &look, "Copy code").clicked() {
                ui.ctx().copy_text(theme["code"].as_str().unwrap_or_default().to_string());
            }
            if secondary(ui, &look, "Forget").clicked() {
                view.send("themeForget", json!({ "name": name }));
            }
        });
    }
    if let Some(name) = written(ui, &look, "Keep this theme as", "Keep this theme as…", "Keep") {
        view.send("themeKeep", json!({ "name": name }));
    }
    if let Some(code) = written(ui, &look, "Theme code", "A code somebody sent you", "Use it") {
        view.send("themeCode", json!({ "code": code }));
    }
}

fn looks(ui: &mut Ui, view: &mut View, _state: &State, raw: &Value) {
    let look = view.look;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for one in raw["more"]["looks"].as_array().into_iter().flatten() {
            let (name, own) = (one["name"].as_str().unwrap_or_default(), one["own"].as_bool().unwrap_or(false));
            let response = chip(ui, &look, name, false);
            if response.clicked() {
                view.send("lookUse", json!({ "name": name, "own": own }));
            }
            if own {
                response.context_menu(|ui| {
                    if ui.button("Forget").clicked() {
                        view.send("lookForget", json!({ "name": name }));
                        ui.close();
                    }
                });
            }
        }
        if raw["more"]["canUndoLook"].as_bool().unwrap_or(false) && secondary(ui, &look, "As it was").clicked() {
            view.send("lookUndo", json!({}));
        }
    });
    ui.add_space(8.0);
    if let Some(name) = written(ui, &look, "Keep this look as", "Keep this look as…", "Keep") {
        view.send("lookKeep", json!({ "name": name }));
    }
}

fn player_bar(ui: &mut Ui, view: &mut View, state: &State, _raw: &Value) {
    bars::picker(ui, view, state);
}

fn layouts(ui: &mut Ui, view: &mut View, state: &State, _raw: &Value) {
    now::picker(ui, view, state);
}

/// Every button the bar can carry; the bar's own choice of them until one is turned on or off.
fn bar_buttons(ui: &mut Ui, view: &mut View, state: &State, raw: &Value) {
    let look = view.look;
    let listed = |list: &str, name: &str| raw["desktop"][list].as_array().is_some_and(|l| l.iter().any(|n| n.as_str() == Some(name)));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for button in raw["desktop"]["buttons"].as_array().into_iter().flatten() {
            let name = button["name"].as_str().unwrap_or_default();
            let on = !listed("hiddenButtons", name) && (name != "STOP" || listed("shownButtons", name));
            if chip(ui, &look, button["title"].as_str().unwrap_or(name), on).clicked() {
                view.send("playerButton", json!({ "name": name, "on": !on }));
            }
        }
    });
    let _ = state;
}

fn hybrid(ui: &mut Ui, view: &mut View, _state: &State, raw: &Value) {
    let look = view.look;
    let on: Vec<&str> = raw["hybridSearch"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for name in raw["hybridServices"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let is = on.contains(&name);
            // The last one stays: a search of nothing finds nothing.
            if chip(ui, &look, crate::marks::name(name), is).clicked() && !(is && on.len() == 1) {
                view.send("hybridSearch", json!({ "provider": name, "on": !is }));
            }
        }
    });
}

fn empty_cache(ui: &mut Ui, view: &mut View, _state: &State, _raw: &Value) {
    let look = view.look;
    if secondary(ui, &look, "Empty it").clicked() {
        view.send("songCacheClear", json!({}));
    }
}

/// Who is signed in where. Signing in and out is Noctorium's own window's.
fn accounts(ui: &mut Ui, view: &mut View, state: &State, raw: &Value) {
    let look = view.look;
    let status = |key: &str| raw[key]["status"].as_str() == Some("connected");
    let is = |key: &str, field: &str| raw[key][field].as_bool().unwrap_or(false);
    let said = |key: &str, field: &str| raw[key][field].as_str().unwrap_or_default().to_string();
    let account = state.raw.get("account").cloned().unwrap_or(Value::Null);
    let rows = [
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
    ];
    egui::Grid::new("accounts").num_columns(2).spacing(vec2(28.0, 8.0)).show(ui, |ui| {
        for (name, on, who) in rows {
            ui.label(RichText::new(name).color(look.text));
            let (words, colour) = match (on, who.is_empty()) {
                (true, true) => ("Signed in".to_string(), look.accent),
                (true, false) => (who, look.accent),
                _ => ("Not signed in".to_string(), look.subtext),
            };
            ui.label(RichText::new(words).color(colour));
            ui.end_row();
        }
    });
    ui.add_space(8.0);
    ui.label(RichText::new("Signing in happens in Noctorium's own window, so your passwords never pass through this one.").font(look::regular(12.0)).color(look.subtext));
    ui.add_space(8.0);
    if primary(ui, &look, "Sign in or out in Noctorium").clicked() {
        view.send("showWindow", json!({ "page": "settings" }));
    }
}

fn version(ui: &mut Ui, view: &mut View, state: &State, _raw: &Value) {
    let look = view.look;
    ui.label(RichText::new(format!("Noctorium {} · Noctorium Rust {}", state.settings.version, crate::version())).color(look.subtext));
    ui.add_space(8.0);
    if secondary(ui, &look, "Check for updates").clicked() {
        view.send("checkUpdates", json!({}));
    }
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
