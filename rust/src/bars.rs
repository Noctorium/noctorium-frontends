//! The player bar, in each of the Kotlin desktop's twelve layouts (`PlayerBars.kt`), and the mini player.

use crate::app::{icon_button, labelled, play_button, Page, Panel, View};
use crate::icons::{self, Icon};
use crate::look;
use crate::seekbar::{self, Times};
use crate::widgets::{self, chip_with, download_button, laid, like_button, line, paint_cover, track_menu};
use crate::{covers, track_json, volume};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder, Vec2};
use noctorium_client::parts::Track;
use noctorium_client::State;
use serde_json::json;

const INSET: f32 = 12.0;
const TOOL: f32 = 34.0;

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
fn in_use(state: &State) -> Vec<&'static str> {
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

/// A row laid from the left in `rect`, nothing between its pieces.
fn row<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    child.spacing_mut().item_spacing = Vec2::ZERO;
    add(&mut child)
}

/// `rect` from `left` to `right`.
fn part(rect: Rect, left: f32, right: f32) -> Rect {
    Rect::from_min_max(pos2(left, rect.top()), pos2(right.max(left), rect.bottom()))
}

/// The bar in force, in `rect`. Answers how much of it takes the pointer, which for the Island is only the pill.
pub fn show(ui: &mut Ui, view: &mut View, state: &State, rect: Rect) -> Rect {
    let look = view.look;
    let style = state.settings.player_bar_style.as_str();
    let top = state.settings.desktop.bar_position == "TOP";
    let w = rect.width();
    let rule = |ui: &Ui, colour: Color32| {
        let y = if top { rect.bottom() - 0.5 } else { rect.top() + 0.5 };
        ui.painter().hline(rect.x_range(), y, Stroke::new(1.0_f32, colour));
    };
    match style {
        "STACKED" => stacked(ui, view, state, rect, w < 900.0),
        "CENTERED" => {
            rule(ui, look.accent.gamma_multiply(0.22));
            centred(ui, view, state, rect, w < 900.0);
        }
        "SLIM" | "SLIM_LEFT" => slim(ui, view, state, rect, style, top),
        "SPOTLIGHT" => spotlight(ui, view, state, rect, w < 900.0),
        "FLOATING" => floating(ui, view, state, rect.shrink(INSET)),
        "ISLAND" => return island(ui, view, state, rect, top),
        "DISPLAY" => {
            rule(ui, look.accent.gamma_multiply(0.22));
            display(ui, view, state, rect);
        }
        "TASKBAR" => taskbar(ui, view, state, rect),
        "TOOLBAR" | "TOOLBAR_2" => {
            rule(ui, look.accent.gamma_multiply(0.22));
            toolbar(ui, view, state, rect, style);
        }
        _ => {
            rule(ui, look.accent.gamma_multiply(0.22));
            inline(ui, view, state, rect);
        }
    }
    rect
}

// ------------------------------------------------------------------------------------------------ The pieces

fn transport_width(shown: &[&str], play: f32, button: f32) -> f32 {
    play + 8.0 + button * (2 + shown.iter().filter(|b| matches!(**b, "SHUFFLE" | "REPEAT" | "STOP")).count()) as f32
}

/// Previous, play and next, with shuffle, stop and repeat where the bar has them.
fn transport(ui: &mut Ui, view: &mut View, state: &State, shown: &[&str], play: f32, button: f32) {
    let look = view.look;
    if shown.contains(&"SHUFFLE") {
        shuffle(ui, view, state, button);
    }
    if icon_button(ui, &look, Icon::Previous, button, false, "Previous track").clicked() {
        view.send("previous", json!({}));
    }
    ui.add_space(4.0);
    let status = state.playback.status.as_str();
    if play_button(ui, &look, status == "playing", status == "resolving", play).clicked() {
        view.send("toggle", json!({}));
    }
    ui.add_space(4.0);
    if shown.contains(&"STOP") {
        stop(ui, view, button);
    }
    if icon_button(ui, &look, Icon::Next, button, false, "Next track").clicked() {
        view.send("next", json!({}));
    }
    if shown.contains(&"REPEAT") {
        repeat(ui, view, state, button);
    }
}

fn stop(ui: &mut Ui, view: &mut View, size: f32) {
    if icon_button(ui, &view.look, Icon::Stop, size, false, "Stop").clicked() {
        view.send("stop", json!({}));
    }
}

pub fn shuffle(ui: &mut Ui, view: &mut View, state: &State, size: f32) {
    if icon_button(ui, &view.look, Icon::Shuffle, size, state.queue.shuffle, "Shuffle").clicked() {
        view.send("shuffle", json!({}));
    }
}

pub fn repeat(ui: &mut Ui, view: &mut View, state: &State, size: f32) {
    let one = state.queue.repeat.eq_ignore_ascii_case("one");
    let on = one || state.queue.repeat.eq_ignore_ascii_case("all");
    if icon_button(ui, &view.look, if one { Icon::RepeatOne } else { Icon::Repeat }, size, on, "Repeat").clicked() {
        view.send("repeat", json!({}));
    }
}

/// The song's cover, which opens Now playing.
fn song_cover(ui: &mut Ui, view: &mut View, state: &State, size: f32, radius: f32) {
    let look = view.look;
    let art = state.current().and_then(|t| view.cover(t.artwork_url.as_deref()));
    let response = widgets::cover(ui, &look, art.as_deref(), size, radius);
    labelled(&response, "Open now playing");
    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        view.page = Page::NowPlaying;
    }
}

/// Title over artist, or over what went wrong, in red. The title opens Now playing, the artist their page.
fn song_words(ui: &mut Ui, view: &mut View, state: &State, width: f32, title: f32, detail: f32, centred: bool) {
    let look = view.look;
    let track = state.current().cloned();
    let gap = title * 0.72;
    let (rect, response) = ui.allocate_exact_size(vec2(width.max(1.0), (title + detail) * 1.5), Sense::click());
    let name = track.as_ref().map_or("Nothing playing", |t| t.title.as_str());
    let error = state.playback.error.as_deref().filter(|e| !e.is_empty());
    let below = error.or(track.as_ref().map(|t| t.artist_line.as_str())).unwrap_or("Choose a track to start");
    let put = |ui: &Ui, text: &str, font, colour, y: f32| {
        let words = laid(ui.painter(), text, font, colour, rect.width(), 1);
        let x = if centred { rect.center().x - words.size().x / 2.0 } else { rect.left() };
        let place = Rect::from_min_size(pos2(x, y - words.size().y / 2.0), words.size());
        ui.painter().galley(place.min, words, colour);
        place
    };
    put(ui, name, look::semibold(title), look.text, rect.center().y - gap + detail * 0.12);
    let quiet = if error.is_some() { look.error } else { look.subtext };
    let artist = put(ui, below, look::regular(detail), quiet, rect.center().y + gap);
    labelled(&response, name);
    if let Some(track) = track {
        let over = ui.interact(artist, response.id.with("artist"), Sense::click());
        if error.is_none() && !track.artist_line.is_empty() {
            if over.hovered() {
                ui.painter().hline(artist.x_range(), artist.bottom() - 1.0, Stroke::new(1.0_f32, quiet));
            }
            if over.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                let artist = track.artists.first().map_or(track.artist_line.clone(), |a| a.name.clone());
                view.open_artist(&track, &artist);
            }
        }
        response.context_menu(|ui| track_menu(ui, view, state, &track));
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            view.page = Page::NowPlaying;
        }
    }
}

/// A button that adds the song to a playlist.
fn add_button(ui: &mut Ui, view: &mut View, state: &State, track: &Track, size: f32) {
    let button = icon_button(ui, &view.look, Icon::AddToPlaylist, size, false, "Add to playlist");
    egui::Popup::menu(&button).show(|ui| add_menu(ui, view, state, track));
}

/// The playlists a song can go in.
pub fn add_menu(ui: &mut Ui, view: &mut View, state: &State, track: &Track) {
    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
        if ui.button("New playlist…").clicked() {
            view.dialog = Some(crate::playlists::Dialog::Name {
                heading: "New playlist".into(),
                hint: "Kept in Noctorium, with this song in it.".into(),
                yes: "Make it",
                text: String::new(),
                command: "createPlaylist",
                fields: json!({ "track": track_json(track) }),
            });
            ui.close();
        }
        // A smart playlist chooses its own songs.
        for local in state.library.local.iter().filter(|l| l.smart.is_none()) {
            if ui.button(&local.title).clicked() {
                view.send("addToPlaylist", json!({ "track": track_json(track), "localId": local.id }));
                ui.close();
            }
        }
        for playlist in state.library.playlists.iter().filter(|p| p.editable && p.provider == track.provider) {
            if ui.button(&playlist.title).clicked() {
                view.send("addToPlaylist", json!({ "track": track_json(track), "key": playlist.key }));
                ui.close();
            }
        }
    });
}

fn tools_width(state: &State, shown: &[&str]) -> f32 {
    let tools = shown.iter().filter(|b| matches!(**b, "DEVICES" | "SLEEP_TIMER" | "QUEUE" | "LYRICS" | "SPEED")).count();
    TOOL * (tools + 1) as f32 + if shown.contains(&"VOLUME") { volume::width(state, TOOL) } else { 0.0 }
}

/// The mini player, then whichever tools are shown, in the app's order.
fn tools(ui: &mut Ui, view: &mut View, state: &State, shown: &[&str]) {
    if icon_button(ui, &view.look, Icon::Mini, TOOL, view.mini, "Mini player").clicked() {
        view.mini = !view.mini;
    }
    tool_buttons(ui, view, state, shown, &["DEVICES", "SLEEP_TIMER", "QUEUE", "LYRICS", "SPEED", "VOLUME"]);
}

fn tool_buttons(ui: &mut Ui, view: &mut View, state: &State, shown: &[&str], order: &[&str]) {
    let look = view.look;
    for tool in order.iter().filter(|t| shown.contains(t)) {
        match *tool {
            "DEVICES" => devices_button(ui, view, state, TOOL),
            "SLEEP_TIMER" => sleep_button(ui, view, state, TOOL),
            "QUEUE" => {
                let button = icon_button(ui, &look, Icon::Queue, TOOL, view.shows(Panel::UpNext), "Up next");
                let count = state.queue.tracks.len();
                if count > 0 {
                    let words = laid(ui.painter(), &count.to_string(), look::semibold(9.0), look.on_accent, 40.0, 1);
                    let size = vec2((words.size().x + 7.0).max(14.0), 14.0);
                    let place = Rect::from_center_size(button.rect.right_top() + vec2(-7.0, 8.0), size);
                    ui.painter().rect_filled(place, 7.0, look.accent);
                    ui.painter().galley(place.center() - words.size() / 2.0, words, look.on_accent);
                }
                if button.clicked() {
                    view.toggle_panel(Panel::UpNext);
                }
            }
            "LYRICS" => {
                if icon_button(ui, &look, Icon::Lyrics, TOOL, view.shows(Panel::Lyrics), "Show lyrics").clicked() {
                    view.toggle_panel(Panel::Lyrics);
                }
            }
            "SPEED" => {
                let speed = state.settings.playback_speed;
                let button = icon_button(ui, &look, Icon::Speed, TOOL, in_use(state).contains(&"SPEED"), &format!("Speed, {speed}×"));
                egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_max_width(230.0);
                    volume::speeds(ui, view, state);
                });
            }
            _ => volume::button(ui, view, state, TOOL),
        }
    }
}

/// Pause after a while, or when the song ends.
pub fn sleep_button(ui: &mut Ui, view: &mut View, state: &State, size: f32) {
    let on = in_use(state).contains(&"SLEEP_TIMER");
    let left = state.playback.sleep.remaining_ms.map(|ms| format!("Sleep timer, {} left", crate::clock(ms)));
    let button = icon_button(ui, &view.look, Icon::Sleep, size, on, left.as_deref().unwrap_or("Sleep timer"));
    egui::Popup::menu(&button).show(|ui| {
        let mut wanted = None;
        for minutes in [15, 30, 45, 60, 90] {
            if ui.button(format!("In {minutes} minutes")).clicked() {
                wanted = Some(json!({ "minutes": minutes }));
            }
        }
        if ui.button("When this song ends").clicked() {
            wanted = Some(json!({ "how": "endOfTrack" }));
        }
        if on {
            ui.separator();
            if state.playback.sleep.remaining_ms.is_some() && ui.button("10 minutes more").clicked() {
                wanted = Some(json!({ "how": "extend", "minutes": 10 }));
            }
            if ui.button("Turn off").clicked() {
                wanted = Some(json!({ "how": "off" }));
            }
        }
        if let Some(fields) = wanted {
            view.send("sleep", fields);
            ui.close();
        }
    });
}

pub fn device_icon(kind: &str) -> Icon {
    match kind.to_lowercase().as_str() {
        "phone" | "mobile" => Icon::Phone,
        "tv" => Icon::Tv,
        "car" => Icon::Car,
        _ => Icon::Computer,
    }
}

/// Where the music plays: this computer, or another of the listener's devices.
pub fn devices_button(ui: &mut Ui, view: &mut View, state: &State, size: f32) {
    let c = &state.connect;
    let button = icon_button(ui, &view.look, Icon::Connect, size, c.target.is_some() || c.controlled_by.is_some(), "Devices");
    egui::Popup::menu(&button).show(|ui| {
        if ui.selectable_label(c.target.is_none(), "This computer").clicked() && c.target.is_some() {
            view.send("bringBack", json!({}));
            ui.close();
        }
        for device in &c.devices {
            let on = c.target.as_ref().is_some_and(|t| t.id == device.id);
            if ui.selectable_label(on, &device.name).clicked() && !on {
                view.send("playOn", json!({ "id": device.id }));
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Connect…").clicked() {
            view.page = Page::Connect;
            ui.close();
        }
    });
}

/// "1:23 / 4:00", or with the time left, as asked for.
fn elapsed(state: &State) -> String {
    format!("{} / {}", crate::clock(state.position_ms()), seekbar::trailing(state, state.position_ms(), seekbar::duration(state)))
}

/// The song's place as a line of three points in a band of ten that seeks.
fn hairline(ui: &mut Ui, view: &mut View, state: &State, rect: Rect) {
    seekbar::seek_area(ui, view, state, rect);
    progress(ui, view, state, Rect::from_center_size(rect.center(), vec2(rect.width(), 3.0)), 1.0);
}

fn progress(ui: &Ui, view: &View, state: &State, line: Rect, alpha: f32) {
    ui.painter().rect_filled(line, 1.5, view.look.ink(0.12 * alpha));
    let played = part(line, line.left(), line.left() + line.width() * seekbar::fraction(view, state));
    ui.painter().rect_filled(played, 1.5, view.look.accent.gamma_multiply(alpha));
}

/// What a lifted bar lies on: a card with a soft shadow and a hairline edge.
fn lifted(ui: &Ui, view: &View, rect: Rect, radius: f32) {
    let shadow = egui::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(110) };
    ui.painter().add(shadow.as_shape(rect, radius));
    let look = view.look;
    ui.painter().rect(rect, radius, if look.light { look.panel } else { look.card }, Stroke::new(1.0_f32, look.ink(0.1)), egui::StrokeKind::Inside);
}

fn lifted_corner(height: f32) -> f32 {
    look::corner(28.0).min(height / 2.0)
}

// ------------------------------------------------------------------------------------------------ The layouts

/// One row: transport, the song's buttons, the song, the seek bar and the tools.
fn inline(ui: &mut Ui, view: &mut View, state: &State, rect: Rect) {
    let (narrow, tight) = (rect.width() < 900.0, rect.width() < 680.0);
    let shown = buttons(state, "INLINE", narrow, tight);
    let inner = rect.shrink2(vec2(16.0, 0.0));
    let right = inner.right() - tools_width(state, &shown);
    let track = state.current().cloned();
    let after = row(ui, part(inner, inner.left(), right), |ui| {
        transport(ui, view, state, &shown, 42.0, 36.0);
        song_buttons(ui, view, state, track.as_ref(), &shown, 34.0, !narrow, !narrow);
        ui.add_space(14.0);
        let song = if tight { 128.0 } else if narrow { 176.0 } else { 230.0 };
        song_cover(ui, view, state, 40.0, 7.0);
        ui.add_space(10.0);
        song_words(ui, view, state, song - 50.0, 13.0, 11.0, false);
        ui.cursor().left()
    });
    row(ui, part(inner, after + 16.0, right - 10.0), |ui| {
        let width = ui.available_width();
        seekbar::seek_bar(ui, view, state, width, Times::Ends);
    });
    row(ui, part(inner, right, inner.right()), |ui| {
        if icon_button(ui, &view.look, Icon::Mini, TOOL, view.mini, "Mini player").clicked() {
            view.mini = !view.mini;
        }
        tool_buttons(ui, view, state, &shown, &["SLEEP_TIMER", "QUEUE", "LYRICS", "SPEED", "VOLUME", "DEVICES"]);
    });
}

/// Like, download and add to a playlist, for the song playing.
#[allow(clippy::too_many_arguments)]
fn song_buttons(ui: &mut Ui, view: &mut View, state: &State, track: Option<&Track>, shown: &[&str], size: f32, download: bool, add: bool) {
    let Some(track) = track else { return };
    ui.add_space(4.0);
    if shown.contains(&"LIKE") {
        like_button(ui, view, state, track, size);
    }
    if download {
        download_button(ui, view, state, track, size);
    }
    if add {
        add_button(ui, view, state, track, size);
    }
}

/// The seek bar across the top; the song, the controls in the true middle and the tools beneath.
fn stacked(ui: &mut Ui, view: &mut View, state: &State, rect: Rect, narrow: bool) {
    let look = view.look;
    ui.painter().rect_filled(rect, 0.0, look::mix(look.panel, look.card, 0.6));
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0_f32, look.accent.gamma_multiply(0.35)));
    let shown = buttons(state, "STACKED", narrow, false);
    row(ui, Rect::from_min_size(rect.min + vec2(16.0, 4.0), vec2(rect.width() - 32.0, 30.0)), |ui| {
        let width = ui.available_width();
        seekbar::seek_bar(ui, view, state, width, Times::Ends);
    });
    let foot = Rect::from_min_max(pos2(rect.left() + 16.0, rect.top() + 34.0), pos2(rect.right() - 16.0, rect.bottom() - 4.0));
    let half = transport_width(&shown, 50.0, 38.0) / 2.0;
    let track = state.current().cloned();
    row(ui, part(foot, foot.left(), foot.center().x - half - 8.0), |ui| {
        let beside = if track.is_some() { TOOL * 2.0 + 4.0 } else { 0.0 };
        song_cover(ui, view, state, 52.0, 11.0);
        ui.add_space(12.0);
        let width = ui.available_width() - beside;
        song_words(ui, view, state, width.min(natural(ui, state, 14.0, 12.0)), 14.0, 12.0, false);
        song_buttons(ui, view, state, track.as_ref(), &shown, TOOL, true, false);
    });
    row(ui, part(foot, foot.center().x - half, foot.center().x + half), |ui| {
        if shown.contains(&"SHUFFLE") {
            shuffle(ui, view, state, 36.0);
        }
        // Previous and next on a tint of their own, either side of play.
        let tonal = |ui: &mut Ui| {
            let place = Rect::from_center_size(ui.cursor().left_center() + vec2(20.0, 0.0), Vec2::splat(38.0));
            ui.painter().circle_filled(place.center(), 19.0, look.wash(0.24));
        };
        tonal(ui);
        if icon_button(ui, &look, Icon::Previous, 40.0, false, "Previous track").clicked() {
            view.send("previous", json!({}));
        }
        ui.add_space(4.0);
        let status = state.playback.status.as_str();
        if play_button(ui, &look, status == "playing", status == "resolving", 50.0).clicked() {
            view.send("toggle", json!({}));
        }
        ui.add_space(4.0);
        if shown.contains(&"STOP") {
            stop(ui, view, 36.0);
        }
        tonal(ui);
        if icon_button(ui, &look, Icon::Next, 40.0, false, "Next track").clicked() {
            view.send("next", json!({}));
        }
        if shown.contains(&"REPEAT") {
            repeat(ui, view, state, 36.0);
        }
    });
    row(ui, part(foot, foot.right() - tools_width(state, &shown), foot.right()), |ui| tools(ui, view, state, &shown));
}

/// How wide the song's words are when nothing cuts them.
fn natural(ui: &Ui, state: &State, title: f32, detail: f32) -> f32 {
    let (name, below) = state.current().map_or(("Nothing playing", "Choose a track to start"), |t| (&t.title, &t.artist_line));
    let width = |text: &str, font| laid(ui.painter(), text, font, Color32::WHITE, f32::INFINITY, 1).size().x;
    width(name, look::semibold(title)).max(width(state.playback.error.as_deref().unwrap_or(below), look::regular(detail))) + 2.0
}

/// The song on the left, the transport over the seek bar in the true middle, the tools on the right.
fn centred(ui: &mut Ui, view: &mut View, state: &State, rect: Rect, narrow: bool) {
    let shown = buttons(state, "CENTERED", narrow, false);
    let inner = rect.shrink2(vec2(16.0, 0.0));
    let middle = (rect.width() * 0.42).clamp(300.0, 560.0);
    let centre = part(inner, inner.center().x - middle / 2.0, inner.center().x + middle / 2.0);
    let track = state.current().cloned();
    row(ui, part(inner, inner.left(), centre.left() - 8.0), |ui| {
        let beside = if track.is_some() { 4.0 + TOOL * if narrow { 1.0 } else { 2.0 } } else { 0.0 };
        song_cover(ui, view, state, 52.0, 10.0);
        ui.add_space(12.0);
        let width = (ui.available_width() - beside).min(natural(ui, state, 14.0, 12.0));
        song_words(ui, view, state, width, 14.0, 12.0, false);
        song_buttons(ui, view, state, track.as_ref(), &shown, TOOL, !narrow, false);
    });
    let controls = transport_width(&shown, 40.0, 36.0);
    let top = Rect::from_min_size(pos2(centre.center().x - controls / 2.0, rect.top() + 9.0), vec2(controls, 42.0));
    row(ui, top, |ui| transport(ui, view, state, &shown, 40.0, 36.0));
    row(ui, Rect::from_min_size(pos2(centre.left(), top.bottom()), vec2(middle, 30.0)), |ui| {
        seekbar::seek_bar(ui, view, state, middle, Times::Ends);
    });
    row(ui, part(inner, inner.right() - tools_width(state, &shown), inner.right()), |ui| tools(ui, view, state, &shown));
}

/// One short row, the song's place a hairline along the edge that faces the page.
fn slim(ui: &mut Ui, view: &mut View, state: &State, rect: Rect, style: &str, top: bool) {
    let look = view.look;
    let narrow = rect.width() < 960.0;
    let shown = buttons(state, style, narrow, false);
    let (line_at, body) = if top {
        (Rect::from_min_max(pos2(rect.left(), rect.bottom() - 10.0), rect.max), Rect::from_min_size(rect.min, vec2(rect.width(), 48.0)))
    } else {
        (Rect::from_min_size(rect.min, vec2(rect.width(), 10.0)), Rect::from_min_max(pos2(rect.left(), rect.bottom() - 48.0), rect.max))
    };
    hairline(ui, view, state, line_at);
    let inner = body.shrink2(vec2(12.0, 0.0));
    let track = state.current().cloned();
    let controls = transport_width(&shown, 34.0, 30.0);
    let first = style == "SLIM_LEFT";
    let beside = if track.is_some() { 4.0 + 32.0 * if narrow { 1.0 } else { 2.0 } } else { 0.0 };
    let tools_at = inner.right() - tools_width(state, &shown);
    let after_song = tools_at - beside - if first { 0.0 } else { controls };
    if first {
        row(ui, inner, |ui| transport(ui, view, state, &shown, 34.0, 30.0));
    }
    let left = inner.left() + if first { controls + 14.0 } else { 0.0 };
    row(ui, part(inner, left, after_song), |ui| {
        song_cover(ui, view, state, 32.0, 6.0);
        ui.add_space(10.0);
        let time = laid(ui.painter(), &elapsed(state), look::regular(11.0), look.subtext, f32::INFINITY, 1);
        let width = ui.available_width() - time.size().x - 18.0;
        // Title and artist on one line, the artist quieter.
        let (place, response) = ui.allocate_exact_size(vec2(width.max(1.0), 40.0), Sense::click());
        let name = track.as_ref().map_or("Nothing playing", |t| t.title.as_str());
        let used = line(ui.painter(), place.left_center(), name, look::semibold(13.0), look.text, place.width());
        let error = state.playback.error.as_deref().filter(|e| !e.is_empty());
        if let Some(second) = error.or(track.as_ref().map(|t| t.artist_line.as_str())).filter(|s| !s.is_empty() && used + 40.0 < place.width()) {
            line(ui.painter(), place.left_center() + vec2(used, 0.0), &format!("  ·  {second}"), look::regular(13.0), if error.is_some() { look.error } else { look.subtext }, place.width() - used);
        }
        labelled(&response, name);
        if let Some(track) = &track {
            response.context_menu(|ui| track_menu(ui, view, state, track));
        }
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && track.is_some() {
            view.page = Page::NowPlaying;
        }
        ui.add_space(10.0);
        let (place, _) = ui.allocate_exact_size(time.size(), Sense::hover());
        ui.painter().galley(place.min, time, look.subtext);
    });
    row(ui, part(inner, after_song, inner.right()), |ui| {
        if !first {
            transport(ui, view, state, &shown, 34.0, 30.0);
        }
        song_buttons(ui, view, state, track.as_ref(), &shown, 32.0, !narrow, false);
        tools(ui, view, state, &shown);
    });
}

/// A large cover and a large title over the colours of the artwork.
fn spotlight(ui: &mut Ui, view: &mut View, state: &State, rect: Rect, narrow: bool) {
    let look = view.look;
    let shown = buttons(state, "SPOTLIGHT", narrow, false);
    ui.painter().rect_filled(rect, 0.0, look::mix(look.panel, look.card, 0.6));
    let track = state.current().cloned();
    let art = track.as_ref().and_then(|t| view.cover(t.artwork_url.as_deref()));
    let (lead, deep) = art.and_then(|url| covers::colours(ui.ctx(), &url)).unwrap_or((look.accent, look.wash(0.35)));
    let half = part(rect, rect.left(), rect.center().x);
    seekbar::gradient(ui.painter(), half, lead.gamma_multiply(0.55), deep.gamma_multiply(0.385), true);
    seekbar::gradient(ui.painter(), part(rect, rect.center().x, rect.right()), deep.gamma_multiply(0.385), Color32::TRANSPARENT, true);
    let inner = rect.shrink2(vec2(18.0, 14.0));
    let like = if shown.contains(&"LIKE") && track.is_some() { 36.0 } else { 0.0 };
    let right = inner.right() - transport_width(&shown, 52.0, 40.0) - 10.0 - like - tools_width(state, &shown);
    row(ui, inner, |ui| song_cover(ui, view, state, 92.0, 14.0));
    let words = part(inner, inner.left() + 110.0, right - 18.0);
    row(ui, Rect::from_min_size(words.min + vec2(0.0, 4.0), vec2(words.width(), 50.0)), |ui| {
        let width = ui.available_width();
        song_words(ui, view, state, width, 19.0, 13.0, false);
    });
    row(ui, Rect::from_min_size(pos2(words.left(), words.top() + 58.0), vec2(words.width(), 30.0)), |ui| {
        let width = ui.available_width();
        seekbar::seek_bar(ui, view, state, width, Times::Ends);
    });
    row(ui, part(inner, right, inner.right()), |ui| {
        transport(ui, view, state, &shown, 52.0, 40.0);
        ui.add_space(10.0);
        if let (Some(track), true) = (&track, like > 0.0) {
            like_button(ui, view, state, track, 36.0);
        }
        tools(ui, view, state, &shown);
    });
}

/// The bar lifted off the window's edge and rounded, over the page.
fn floating(ui: &mut Ui, view: &mut View, state: &State, rect: Rect) {
    let look = view.look;
    let (narrow, line_only, tight) = (rect.width() < 900.0, rect.width() < 820.0, rect.width() < 680.0);
    let shown = buttons(state, "FLOATING", narrow, tight);
    let corner = lifted_corner(64.0);
    ui.interact(rect, ui.id().with("floating"), Sense::click_and_drag());
    lifted(ui, view, rect, corner);
    let inner = rect.shrink2(vec2(18.0, 0.0));
    let right = inner.right() - tools_width(state, &shown);
    let track = state.current().cloned();
    let after = row(ui, part(inner, inner.left(), right), |ui| {
        transport(ui, view, state, &shown, 40.0, 34.0);
        song_buttons(ui, view, state, track.as_ref(), &shown, 34.0, !narrow, !narrow);
        ui.add_space(14.0);
        let time = if line_only { 96.0 } else { 0.0 };
        let song = if line_only { ui.available_width() - time - 10.0 } else if narrow { 176.0 } else { 230.0 };
        song_cover(ui, view, state, 40.0, 9.0);
        ui.add_space(10.0);
        song_words(ui, view, state, song - 50.0, 13.0, 11.0, false);
        if line_only {
            ui.add_space(8.0);
            ui.label(RichText::new(elapsed(state)).font(look::regular(11.0)).color(look.subtext));
        }
        ui.cursor().left()
    });
    if line_only {
        let foot = Rect::from_min_max(pos2(rect.left() + corner + 6.0, rect.bottom() - 10.0), pos2(rect.right() - corner - 6.0, rect.bottom()));
        hairline(ui, view, state, foot);
    } else {
        row(ui, part(inner, after + 16.0, right - 10.0), |ui| {
            let width = ui.available_width();
            seekbar::seek_bar(ui, view, state, width, Times::Ends);
        });
    }
    row(ui, part(inner, right, inner.right()), |ui| tools(ui, view, state, &shown));
}

/// A small pill in the middle, which opens into the seek bar and the volume while it is pointed at.
fn island(ui: &mut Ui, view: &mut View, state: &State, rect: Rect, top: bool) -> Rect {
    let shown = buttons(state, "ISLAND", false, false);
    let id = ui.id().with("island");
    let now = ui.input(|i| i.time);
    // Open while pointed at, held or with a menu of its own out, and for a moment after.
    let last = ui.data(|d| d.get_temp::<(Rect, f64)>(id));
    let over = last.is_some_and(|(place, _)| ui.input(|i| i.pointer.hover_pos().is_some_and(|p| place.contains(p))));
    let menu = last.is_some_and(|(_, at)| now - at < 0.42) && egui::Popup::is_any_open(ui.ctx());
    let kept = if over || view.seeking.is_some() || menu { now } else { last.map_or(f64::MIN, |l| l.1) };
    let open = now - kept < 0.42;
    if open && !over {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
    }
    let grown = ui.ctx().animate_bool(id, open);
    let width = (420.0 + 120.0 * grown).min(rect.width() - 24.0);
    let extra = 40.0 * grown;
    let size = vec2(width, 52.0 + extra);
    let place = if top {
        Rect::from_min_size(pos2(rect.center().x - width / 2.0, rect.top() + INSET), size)
    } else {
        Rect::from_min_size(pos2(rect.center().x - width / 2.0, rect.bottom() - INSET - size.y), size)
    };
    ui.data_mut(|d| d.insert_temp(id, (place, kept)));
    ui.interact(place, id.with("face"), Sense::click_and_drag());
    let corner = lifted_corner(52.0);
    lifted(ui, view, place, corner);
    let body = if top { Rect::from_min_size(place.min, vec2(width, 52.0)) } else { Rect::from_min_max(pos2(place.left(), place.bottom() - 52.0), place.max) };
    if grown > 0.6 {
        let seek = if top { Rect::from_min_max(pos2(place.left(), body.bottom()), place.max) } else { Rect::from_min_max(place.min, pos2(place.right(), body.top())) };
        let seek = Rect::from_min_max(seek.min + vec2(16.0, if top { 0.0 } else { 6.0 }), seek.max - vec2(10.0, if top { 6.0 } else { 0.0 }));
        let extras = [("SPEED", TOOL), ("VOLUME", volume::width(state, TOOL))].iter().filter(|(b, _)| shown.contains(b)).map(|(_, w)| w).sum::<f32>();
        row(ui, seek, |ui| {
            seekbar::seek_bar(ui, view, state, seek.width() - extras - 4.0, Times::Ends);
            ui.add_space(4.0);
            tool_buttons(ui, view, state, &shown, &["SPEED", "VOLUME"]);
        });
    }
    let inner = Rect::from_min_max(body.min + vec2(8.0, 0.0), body.max - vec2(10.0, 0.0));
    let going: Vec<&str> = shown.iter().copied().filter(|b| matches!(*b, "SLEEP_TIMER" | "DEVICES")).collect();
    let right = inner.right() - transport_width(&[], 36.0, 32.0) - TOOL * going.len() as f32;
    row(ui, part(inner, inner.left(), right - 6.0), |ui| {
        song_cover(ui, view, state, 36.0, (corner - 8.0).max(4.0));
        ui.add_space(10.0);
        let width = ui.available_width();
        song_words(ui, view, state, width, 13.0, 11.0, false);
    });
    row(ui, part(inner, right, inner.right()), |ui| {
        transport(ui, view, state, &[], 36.0, 32.0);
        tool_buttons(ui, view, state, &going, &["SLEEP_TIMER", "DEVICES"]);
    });
    if grown < 1.0 {
        let inset = corner.max(14.0);
        let foot = Rect::from_min_max(pos2(body.left() + inset, body.bottom() - 6.0), pos2(body.right() - inset, body.bottom() - 3.0));
        progress(ui, view, state, foot, 1.0 - grown);
    }
    place
}

/// The song in a display at the centre, as a stereo shows it.
fn display(ui: &mut Ui, view: &mut View, state: &State, rect: Rect) {
    let look = view.look;
    let w = rect.width();
    let (narrow, tight) = (w < 900.0, w < 700.0);
    let shown = buttons(state, "DISPLAY", narrow, tight);
    let inner = rect.shrink2(vec2(16.0, 0.0));
    let track = state.current().cloned();
    let download = !narrow && track.is_some();
    let tools_wide = tools_width(state, &shown) + if download { TOOL } else { 0.0 };
    let side = tools_wide.max(transport_width(&shown, 38.0, 32.0)) + 8.0;
    let middle = (w * 0.46).min(660.0).min(inner.width() - side * 2.0).max(200.0);
    row(ui, inner, |ui| transport(ui, view, state, &shown, 38.0, 32.0));
    row(ui, part(inner, inner.right() - tools_wide, inner.right()), |ui| {
        if let (Some(track), true) = (&track, download) {
            download_button(ui, view, state, track, TOOL);
        }
        tools(ui, view, state, &shown);
    });
    let card = Rect::from_center_size(rect.center(), vec2(middle, 62.0));
    let corner = look::corner(8.0);
    ui.painter().rect_filled(card, corner, look.raised);
    seekbar::gradient(ui.painter(), Rect::from_min_size(card.min, vec2(middle, 7.0)), look.ink(0.07), Color32::TRANSPARENT, false);
    let art = track.as_ref().and_then(|t| view.cover(t.artwork_url.as_deref()));
    let square = Rect::from_min_size(card.min, Vec2::splat(62.0));
    paint_cover(ui, &look, art.as_deref(), square, 8.0, Icon::Note);
    let opened = ui.interact(square, ui.id().with("display-cover"), Sense::click());
    labelled(&opened, "Open now playing");
    if opened.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && track.is_some() {
        view.page = Page::NowPlaying;
    }
    ui.painter().rect_stroke(card, corner, Stroke::new(1.0_f32, look.ink(0.09)), egui::StrokeKind::Inside);
    let inside = Rect::from_min_max(pos2(square.right() + 8.0, card.top()), card.max - vec2(8.0, 0.0));
    let liked = shown.contains(&"LIKE") && track.is_some();
    let clear = if liked { 26.0 } else { 0.0 };
    row(ui, Rect::from_min_size(inside.min + vec2(clear, 2.0), vec2(inside.width() - clear * 2.0, 36.0)), |ui| {
        let width = ui.available_width();
        song_words(ui, view, state, width, 13.0, 11.0, true);
    });
    row(ui, Rect::from_min_max(pos2(inside.left(), card.bottom() - 25.0), inside.max), |ui| {
        let width = ui.available_width();
        seekbar::seek_bar_in(ui, view, state, width, Times::Ends, true);
    });
    if let (Some(track), true) = (&track, liked) {
        row(ui, Rect::from_min_size(card.right_top() + vec2(-30.0, 2.0), Vec2::splat(28.0)), |ui| like_button(ui, view, state, track, 28.0));
    }
}

/// A desktop's taskbar: Start, a quick launch of the controls, the song as a pressed button, and a tray with the clock.
fn taskbar(ui: &mut Ui, view: &mut View, state: &State, rect: Rect) {
    let look = view.look;
    let narrow = rect.width() < 900.0;
    let shown = buttons(state, "TASKBAR", narrow, false);
    let face = look::mix(look.panel, look.card, 0.6);
    ui.painter().rect_filled(rect, 0.0, face);
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0_f32, look.ink(0.16)));
    let inner = rect.shrink2(vec2(6.0, 6.0));
    let clock = chrono::Local::now().format("%H:%M").to_string();
    let clock_wide = if state.settings.taskbar_clock { 52.0 } else { 0.0 };
    let tray = tools_width(state, &shown) + clock_wide + 12.0;
    let track = state.current().cloned();
    let left = row(ui, inner, |ui| {
        let (start, response) = ui.allocate_exact_size(vec2(84.0, 40.0), Sense::click());
        let hover = ui.ctx().animate_bool(response.id, response.hovered());
        ui.painter().rect(start, look::corner(6.0), look::mix(look.wash(0.28), look.accent, 0.15 * hover), Stroke::new(1.0_f32, look.ink(0.16)), egui::StrokeKind::Inside);
        row(ui, start.shrink2(vec2(10.0, 0.0)), |ui| {
            widgets::mark(ui, 20.0);
        });
        line(ui.painter(), start.left_center() + vec2(36.0, 0.0), "Start", look::bold(14.0), look.text, 48.0);
        labelled(&response, "Start");
        if response.on_hover_text("Open Now playing").clicked() {
            view.page = Page::NowPlaying;
        }
        ui.add_space(6.0);
        transport(ui, view, state, &shown, 34.0, 32.0);
        song_buttons(ui, view, state, track.as_ref(), &shown, 32.0, false, false);
        ui.add_space(8.0);
        ui.cursor().left()
    });
    let song = part(inner, left, (left + 280.0).min(inner.right() - tray - 100.0));
    if song.width() > 60.0 {
        ui.painter().rect(song, look::corner(4.0), look.ink(0.12), Stroke::new(1.0_f32, look.ink(0.2)), egui::StrokeKind::Inside);
        row(ui, song.shrink2(vec2(6.0, 0.0)), |ui| {
            song_cover(ui, view, state, 28.0, 4.0);
            ui.add_space(8.0);
            let width = ui.available_width();
            song_words(ui, view, state, width, 12.0, 10.0, false);
        });
    }
    row(ui, part(inner, song.right() + 10.0, inner.right() - tray - 6.0), |ui| {
        let width = ui.available_width();
        if width > 60.0 {
            seekbar::seek_bar(ui, view, state, width, if width > 200.0 { Times::Ends } else { Times::None });
        }
    });
    let place = part(inner, inner.right() - tray, inner.right());
    ui.painter().rect(place, look::corner(4.0), look.ink(0.05), Stroke::new(1.0_f32, look.ink(0.1)), egui::StrokeKind::Inside);
    row(ui, place.shrink2(vec2(6.0, 0.0)), |ui| {
        tools(ui, view, state, &shown);
        if clock_wide > 0.0 {
            ui.painter().text(place.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, clock, look::regular(12.0), look.text);
        }
    });
}

/// A desktop music player's toolbar: flat buttons, a slider with the time after it, then the modes and the volume.
fn toolbar(ui: &mut Ui, view: &mut View, state: &State, rect: Rect, style: &str) {
    let look = view.look;
    let (narrow, tight) = (rect.width() < 1000.0, rect.width() < 780.0);
    let shown = buttons(state, style, narrow, tight);
    let first = style == "TOOLBAR";
    let inner = rect.shrink2(vec2(16.0, 0.0));
    let track = state.current().cloned();
    let status = state.playback.status.as_str();
    let left = row(ui, inner, |ui| {
        if !tight {
            song_cover(ui, view, state, 40.0, 7.0);
            ui.add_space(10.0);
            song_words(ui, view, state, if narrow { 120.0 } else { 180.0 }, 13.0, 11.0, false);
            ui.add_space(12.0);
        }
        if let (Some(track), true) = (&track, first) {
            add_button(ui, view, state, track, TOOL);
        }
        if icon_button(ui, &look, Icon::Previous, TOOL, false, "Previous track").clicked() {
            view.send("previous", json!({}));
        }
        if first {
            // Play and pause are two buttons here, as they were on the players this is drawn after.
            if icon_button(ui, &look, Icon::Play, TOOL, status == "playing", "Play").clicked() && status != "playing" {
                view.send("toggle", json!({}));
            }
            if icon_button(ui, &look, Icon::Pause, TOOL, status == "paused", "Pause").clicked() && status == "playing" {
                view.send("toggle", json!({}));
            }
        } else {
            let playing = status == "playing";
            if icon_button(ui, &look, if playing { Icon::Pause } else { Icon::Play }, TOOL, false, if playing { "Pause" } else { "Play" }).clicked() {
                view.send("toggle", json!({}));
            }
        }
        if shown.contains(&"STOP") {
            stop(ui, view, TOOL);
        }
        if icon_button(ui, &look, Icon::Next, TOOL, false, "Next track").clicked() {
            view.send("next", json!({}));
        }
        ui.cursor().left()
    });
    let like = !first && shown.contains(&"LIKE") && track.is_some();
    let modes = shown.iter().filter(|b| matches!(**b, "SHUFFLE" | "REPEAT")).count() + usize::from(like);
    let right = inner.right() - tools_width(state, &shown) - TOOL * modes as f32;
    row(ui, part(inner, left + 12.0, right - 10.0), |ui| {
        let width = ui.available_width();
        seekbar::seek_bar(ui, view, state, width, Times::After);
    });
    row(ui, part(inner, right, inner.right()), |ui| {
        if let (Some(track), true) = (&track, like) {
            like_button(ui, view, state, track, TOOL);
        }
        if !first {
            tool_buttons(ui, view, state, &shown, &["LYRICS", "QUEUE"]);
        }
        if shown.contains(&"REPEAT") {
            repeat(ui, view, state, TOOL);
        }
        if shown.contains(&"SHUFFLE") {
            shuffle(ui, view, state, TOOL);
        }
        tool_buttons(ui, view, state, &shown, &["SLEEP_TIMER", "DEVICES", "SPEED", "VOLUME"]);
        if icon_button(ui, &look, Icon::Mini, TOOL, view.mini, "Mini player").clicked() {
            view.mini = !view.mini;
        }
    });
}

// --------------------------------------------------------------------------------------------- The mini player

/// The player in a small window of its own, over the others.
pub fn mini_player(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let rect = ui.max_rect().shrink2(vec2(12.0, 10.0));
    row(ui, Rect::from_min_size(rect.min, vec2(rect.width(), 64.0)), |ui| {
        song_cover(ui, view, state, 64.0, 8.0);
        ui.add_space(12.0);
        let width = ui.available_width() - 34.0;
        song_words(ui, view, state, width, 14.0, 12.0, false);
        if icon_button(ui, &look, Icon::Expand, 30.0, false, "Back to the whole window").clicked() {
            view.mini = false;
        }
    });
    hairline(ui, view, state, Rect::from_min_size(rect.min + vec2(0.0, 70.0), vec2(rect.width(), 10.0)));
    let foot = Rect::from_min_max(pos2(rect.left(), rect.top() + 82.0), rect.max);
    line(ui.painter(), foot.left_center(), &elapsed(state), look::regular(11.0), look.subtext, 100.0);
    let controls = transport_width(&[], 36.0, 30.0);
    row(ui, part(foot, foot.center().x - controls / 2.0, foot.center().x + controls / 2.0), |ui| transport(ui, view, state, &[], 36.0, 30.0));
    let wide = volume::width(state, TOOL).min(foot.width() / 2.0 - controls / 2.0);
    row(ui, part(foot, foot.right() - wide, foot.right()), |ui| volume::button(ui, view, state, TOOL));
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

/// The chips Settings chooses the bar with.
pub fn picker(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (name, title) in STYLES {
            if chip_with(ui, &look, None, title, state.settings.player_bar_style == name, 40.0).clicked() {
                view.send("playerBar", json!({ "name": name }));
            }
        }
    });
}

/// An icon at the middle of `rect`.
pub fn icon_at(ui: &Ui, rect: Rect, size: f32, icon: Icon, colour: Color32) {
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(size)), icon, colour);
}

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
