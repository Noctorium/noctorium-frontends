//! What lies over the page: the menus, the dialogs, and the keyboard's shortcuts.

use crate::app::{open_kind, App};
use crate::fill::list;
use crate::{Choice, Find, MenuLine, Over, Pair, Rule, Smart};
use noctorium_client::desktop::keys::{act, repeats, Act, Held, KEYS};
use noctorium_client::desktop::playlists::{full, ready_made, service_name, ORDERS, RULES, SERVICES};
use noctorium_client::desktop::{is_artist, marks, track_json, Page, Panel, LAYOUTS};
use noctorium_client::parts::{LocalPlaylist, Playlist, Track};
use serde_json::{json, Value};
use slint::platform::Key;
use slint::{ComponentHandle, ModelRc, VecModel};

/// How many songs a smart playlist may have.
pub const LIMITS: [i64; 5] = [25, 50, 100, 200, 500];

type Does = Box<dyn FnOnce(&mut App)>;

/// A line of a menu, and what it does.
pub struct Line {
    shown: MenuLine,
    does: Option<Does>,
}

impl Line {
    pub fn new(text: impl Into<String>, does: impl FnOnce(&mut App) + 'static) -> Line {
        Line { shown: MenuLine { text: text.into().into(), ..Default::default() }, does: Some(Box::new(does)) }
    }

    fn rule() -> Line {
        Line { shown: MenuLine { rule: true, ..Default::default() }, does: None }
    }

    /// Sends `kind` with `fields`.
    fn send(text: impl Into<String>, kind: &'static str, fields: Value) -> Line {
        Line::new(text, move |app| app.send(kind, fields))
    }

    fn lit(mut self, on: bool) -> Line {
        self.shown.on = on;
        self
    }

    /// It opens another menu in this one's place.
    fn more(mut self) -> Line {
        self.shown.more = true;
        self
    }
}

/// What the open dialog does once it is answered.
pub enum Ask {
    /// Asks for a name, and sends `command` with it as `title` beside `fields`.
    Name { command: &'static str, fields: Value },
    /// Asks whether to go ahead with what cannot be taken back.
    Sure { command: &'static str, fields: Value },
    /// A smart playlist's rules: a new one's, or those of the playlist `of`.
    Smart { of: Option<String>, rules: Value },
    Keys,
}

impl App {
    // -------------------------------------------------------------------------------------------------------- menus

    pub fn open_menu(&mut self, lines: Vec<Line>, x: f32, y: f32) {
        if lines.is_empty() {
            return;
        }
        let over = self.win.global::<Over>();
        over.set_menu(ModelRc::new(VecModel::from_iter(lines.iter().map(|l| l.shown.clone()))));
        over.set_menu_x(x);
        over.set_menu_y(y);
        over.set_hint("".into());
        over.set_menu_open(true);
        self.menu = lines;
    }

    pub fn pick(&mut self, index: usize) {
        self.win.global::<Over>().set_menu_open(false);
        let mut lines = std::mem::take(&mut self.menu);
        if let Some(does) = lines.get_mut(index).and_then(|l| l.does.take()) {
            does(self);
        }
    }

    /// A song, right-clicked anywhere it is shown: Kotlin's `SongMenu`, the parts Noctorium does.
    pub fn song_menu(&mut self, list: &str, index: usize, x: f32, y: f32) {
        let Some(track) = self.songs_in(list).into_iter().nth(index) else { return };
        let one = |text: &str, kind: &'static str| Line::send(text, kind, json!({ "track": track_json(&track) }));
        let mut lines = vec![one("Play next", "playNext"), one("Add to queue", "addToQueue"), one("Start radio", "radio")];
        let adding = track.clone();
        lines.push(
            Line::new("Add to playlist", move |app| {
                let add = app.add_menu(&adding);
                app.open_menu(add, x, y);
            })
            .more(),
        );
        for artist in &track.artists {
            let (track, name) = (track.clone(), artist.name.clone());
            lines.push(Line::new(format!("Go to {name}"), move |app| app.open_artist(&track, &name)));
        }
        lines.push(one(if self.state.is_liked(&track) { "Unlike" } else { "Like" }, "like"));
        if self.state.queue.radio.is_some() && self.state.queue.tracks.iter().any(|t| t.key == track.key) {
            lines.push(one("Not for this radio", "notForRadio"));
        }
        lines.push(one("Pin to Home", "pin"));
        lines.push(one("Download", "download"));
        if self.state.raw.get("downloads").is_some_and(|d| d["canSaveAsMp3"] == true) {
            lines.push(one("Save as MP3", "export"));
        }
        lines.push(one("Copy link", "copyLink"));
        if track.source_url.starts_with("https://") {
            let url = track.source_url.clone();
            lines.push(Line::new(format!("Open on {}", marks::name(&track.provider)), move |app| app.browse(&url)));
        }
        if let Some(mut fields) = self.within().filter(|_| list == "open") {
            fields["track"] = track_json(&track);
            lines.push(Line::rule());
            lines.push(Line::send("Take out of this playlist", "removeFromPlaylist", fields));
        }
        self.open_menu(lines, x, y);
    }

    /// The playlists a song can go in.
    fn add_menu(&self, track: &Track) -> Vec<Line> {
        let song = track_json(track);
        let fields = json!({ "track": song });
        let mut lines = vec![Line::new("New playlist…", move |app| app.ask_name("New playlist", "Kept in Noctorium, with this song in it.", "Make it", "", "createPlaylist", fields))];
        let lib = &self.state.library;
        // A smart playlist chooses its own songs.
        lines.extend(lib.local.iter().filter(|l| l.smart.is_none()).map(|l| Line::send(&l.title, "addToPlaylist", json!({ "track": song, "localId": l.id }))));
        lines.extend(lib.playlists.iter().filter(|p| p.editable && p.provider == track.provider).map(|p| Line::send(&p.title, "addToPlaylist", json!({ "track": song, "key": p.key }))));
        lines
    }

    /// A playlist or an artist by its key, wherever it is shown.
    fn list_by(&self, key: &str) -> Option<Playlist> {
        let (lib, home) = (&self.state.library, &self.state.home);
        let shown = lib.playlists.iter().chain(&lib.open).chain(home.sections.iter().flat_map(|s| &s.playlists));
        let rows = lib.artist.iter().flat_map(|a| &a.rows).flat_map(|r| &r.playlists);
        shown.chain(rows).chain(&self.state.search.playlists).find(|p| p.key == key).cloned()
    }

    pub fn list_menu(&mut self, key: &str, x: f32, y: f32) {
        let lib = &self.state.library;
        let local = match key.strip_prefix("local:") {
            Some(id) => lib.local.iter().chain(&lib.open_local).find(|l| l.id == id).cloned(),
            None if key == "open" && open_kind(lib) == "local" => lib.open_local.clone(),
            None => None,
        };
        let lines = if let Some(local) = local {
            self.local_lines(&local)
        } else {
            let found = if key == "open" { lib.open.clone() } else { self.list_by(key) };
            found.map(|p| self.playlist_lines(&p)).unwrap_or_default()
        };
        self.open_menu(lines, x, y);
    }

    fn playlist_lines(&self, playlist: &Playlist) -> Vec<Line> {
        let key = json!({ "key": playlist.key });
        let opens = playlist.key.clone();
        let mut lines = if is_artist(playlist) {
            vec![Line::new("Open their page", move |app| app.open_list(&opens)), Line::send("Start their radio", "artistRadio", json!({ "name": playlist.title }))]
        } else {
            vec![
                Line::send("Play", "playPlaylist", key.clone()),
                Line::send("Shuffle", "playPlaylist", json!({ "key": playlist.key, "shuffle": true })),
                Line::new("Open", move |app| app.open_list(&opens)),
            ]
        };
        let lib = &self.state.library;
        if lib.playlists.iter().any(|p| p.key == playlist.key) {
            lines.push(Line::send(pin_words(lib.pinned.contains(&playlist.key)), "togglePin", key.clone()));
        }
        let service = marks::name(&playlist.provider);
        if let Some(url) = playlist.source_url.clone().filter(|u| u.starts_with("https://")) {
            let copied = url.clone();
            lines.push(Line::rule());
            lines.push(Line::new("Copy link", move |app| app.copy(&copied)));
            lines.push(Line::new(format!("Open on {service}"), move |app| app.browse(&url)));
        }
        if playlist.editable && !playlist.liked {
            let public = playlist.is_public == Some(true);
            let (title, renames, deletes) = (playlist.title.clone(), key.clone(), key);
            lines.push(Line::rule());
            lines.push(rename(title.clone(), format!("Renamed on {service} too."), renames));
            lines.push(Line::send(if public { "Make private" } else { "Make public" }, "visibility", json!({ "key": playlist.key, "public": !public })));
            lines.push(delete(title, format!("It is deleted from {service}, not only from here."), deletes));
        }
        lines
    }

    /// One of Noctorium's own playlists.
    fn local_lines(&self, local: &LocalPlaylist) -> Vec<Line> {
        let (id, pin, title) = (json!({ "localId": local.id }), format!("local:{}", local.id), local.title.clone());
        let opens = pin.clone();
        let mut lines = vec![
            Line::send("Play", "playLocal", json!({ "id": local.id })),
            Line::send("Shuffle", "playLocal", json!({ "id": local.id, "shuffle": true })),
            Line::new("Open", move |app| app.open_list(&opens)),
            Line::send(pin_words(self.state.library.pinned.contains(&pin)), "togglePin", json!({ "key": pin })),
            Line::rule(),
        ];
        if let Some(rules) = &local.smart {
            let (of, title, rules) = (local.id.clone(), title.clone(), full(rules));
            lines.push(Line::new("Edit rules…", move |app| app.ask_smart(Some(of), &title, rules)));
        }
        lines.push(rename(title.clone(), String::new(), id.clone()));
        lines.push(delete(title, "Its songs stay wherever else they are.".into(), id));
        lines
    }

    pub fn button_menu(&mut self, which: &str, x: f32, y: f32) {
        let state = &self.state;
        let page = |text: &str, page: Page| Line::new(text, move |app| app.go(page as i32));
        let lines = match which {
            "home" => vec![
                page("Your account", Page::Account),
                page("Listen together", Page::Together),
                page("Year in review", Page::Year),
                Line::send("Stats", "showWindow", json!({ "page": "account" })),
                Line::new("Keyboard shortcuts", App::show_keys),
            ],
            "queue" => vec![
                Line::send("Shuffle what comes after", "shuffleUpcoming", json!({})),
                Line::send("Clear what comes after", "clearUpcoming", json!({})),
                Line::new("Save as a playlist…", |app| app.ask_name("Save the queue", "Every song once, in the queue's order.", "Save", "", "saveQueue", json!({}))),
            ],
            "sleep" => {
                let mut lines: Vec<Line> = [15, 30, 45, 60, 90].iter().map(|m| Line::send(format!("In {m} minutes"), "sleep", json!({ "minutes": m }))).collect();
                lines.push(Line::send("When this song ends", "sleep", json!({ "how": "endOfTrack" })));
                if !matches!(state.playback.sleep.kind.as_str(), "" | "off") {
                    lines.push(Line::rule());
                    if state.playback.sleep.remaining_ms.is_some() {
                        lines.push(Line::send("10 minutes more", "sleep", json!({ "how": "extend", "minutes": 10 })));
                    }
                    lines.push(Line::send("Turn off", "sleep", json!({ "how": "off" })));
                }
                lines
            }
            "devices" => {
                let target = state.connect.target.as_ref();
                let here = target.is_none();
                let mut lines = vec![Line::new("This computer", move |app| {
                    if !here {
                        app.send("bringBack", json!({}));
                    }
                })
                .lit(here)];
                for device in &state.connect.devices {
                    let (on, id) = (target.is_some_and(|t| t.id == device.id), device.id.clone());
                    let line = Line::new(&device.name, move |app| {
                        if !on {
                            app.send("playOn", json!({ "id": id }));
                        }
                    });
                    lines.push(line.lit(on));
                }
                lines.push(Line::rule());
                lines.push(page("Connect…", Page::Connect));
                lines
            }
            "layout" => {
                let now = state.settings.desktop.now_playing_layout.as_str();
                let now = if now.is_empty() { "SIDE_BY_SIDE" } else { now };
                LAYOUTS.iter().map(|(name, title)| Line::send(*title, "nowPlayingLayout", json!({ "name": name })).lit(now == *name)).collect()
            }
            "add" => state.current().map(|t| self.add_menu(t)).unwrap_or_default(),
            _ => Vec::new(),
        };
        self.open_menu(lines, x, y);
    }

    // ------------------------------------------------------------------------------------------------------ dialogs

    fn open_dialog(&mut self, which: &str, heading: &str, detail: &str, yes: &str, text: &str, ask: Ask) {
        let over = self.win.global::<Over>();
        over.set_heading(heading.into());
        over.set_detail(detail.into());
        over.set_yes(yes.into());
        over.set_text(text.into());
        over.set_pop("".into());
        over.set_hint("".into());
        over.set_dialog(which.into());
        self.ask = Some(ask);
    }

    fn close_dialog(&mut self) {
        self.win.global::<Over>().set_dialog("".into());
        self.ask = None;
        self.after.push(Box::new(|win| win.invoke_take_keys()));
    }

    fn ask_name(&mut self, heading: &str, hint: &str, yes: &str, text: &str, command: &'static str, fields: Value) {
        self.open_dialog("name", heading, hint, yes, text, Ask::Name { command, fields });
    }

    pub fn new_playlist(&mut self, smart: bool) {
        if smart {
            self.ask_smart(None, "", full(&json!({})));
        } else {
            self.ask_name("New playlist", "Kept in Noctorium on this computer.", "Make it", "", "createPlaylist", json!({}));
        }
    }

    pub fn show_keys(&mut self) {
        let mut rows = Vec::new();
        let mut group = "";
        let row = |left: &str, right: String, heading: bool| Pair { left: left.into(), right: right.into(), heading, lit: false };
        for (of, title, chords, _) in KEYS {
            if *of != group {
                group = of;
                rows.push(row(group, String::new(), true));
            }
            rows.push(row(title, chords.iter().map(|(held, key)| written(*held, key)).collect::<Vec<_>>().join("  or  "), false));
        }
        rows.push(row("Close what is open, or go back", "Esc".into(), false));
        rows.push(row("Go back", "Alt+Left, or the mouse's back button".into(), false));
        self.win.global::<Over>().set_keys(ModelRc::new(VecModel::from(rows)));
        self.open_dialog("keys", "", "", "", "", Ask::Keys);
    }

    pub fn answer(&mut self, yes: bool) {
        let title = self.win.global::<Over>().get_text().trim().to_string();
        if yes {
            // Nameless, it stays open until it has one.
            let nameless = title.is_empty() && matches!(self.ask, Some(Ask::Name { .. } | Ask::Smart { of: None, .. }));
            if nameless {
                return;
            }
            match self.ask.take() {
                Some(Ask::Name { command, mut fields }) => {
                    fields["title"] = json!(title);
                    self.send(command, fields);
                }
                Some(Ask::Sure { command, fields }) => self.send(command, fields),
                Some(Ask::Smart { of: Some(id), rules }) => self.send("setSmartRules", json!({ "localId": id, "rules": rules })),
                Some(Ask::Smart { of: None, rules }) => self.send("createSmart", json!({ "title": title, "rules": rules })),
                Some(Ask::Keys) | None => {}
            }
        }
        self.close_dialog();
    }

    // --------------------------------------------------------------------------------------------- smart playlists

    fn ask_smart(&mut self, of: Option<String>, title: &str, rules: Value) {
        let making = of.is_none();
        let view = self.win.global::<Smart>();
        view.set_making(making);
        view.set_ready(ModelRc::new(VecModel::from_iter(ready_made().iter().map(|(title, _)| chip(title, false)))));
        self.open_dialog("smart", if making { "New smart playlist" } else { "Edit rules" }, "", if making { "Make it" } else { "Save" }, title, Ask::Smart { of, rules });
        self.smart_rows();
        self.smart_chips();
    }

    /// The rules being written, while they are.
    fn rules(&mut self) -> Option<&mut Value> {
        match &mut self.ask {
            Some(Ask::Smart { rules, .. }) => Some(rules),
            _ => None,
        }
    }

    fn smart_chips(&mut self) {
        let Some(rules) = self.rules().cloned() else { return };
        let view = self.win.global::<Smart>();
        view.set_all(rules["matchAll"].as_bool().unwrap_or(true));
        list!(view, get_limits, set_limits, LIMITS.iter().map(|n| chip(&format!("{n} songs"), rules["limit"].as_i64() == Some(*n))).collect());
        list!(view, get_orders, set_orders, ORDERS.iter().map(|(name, title)| chip(title, rules["order"].as_str() == Some(name))).collect());
    }

    /// Every rule's row made anew: what was written in a box would otherwise stay with its place in the list.
    fn smart_rows(&mut self) {
        let Some(rules) = self.rules().cloned() else { return };
        let rows = rules["rules"].as_array().into_iter().flatten().map(rule_row);
        self.win.global::<Smart>().set_rules(ModelRc::new(VecModel::from_iter(rows)));
    }

    pub fn smart_start(&mut self, index: usize) {
        let Some((title, made)) = ready_made().into_iter().nth(index) else { return };
        if let Some(rules) = self.rules() {
            *rules = full(&made);
        }
        self.win.global::<Over>().set_text(title.into());
        self.smart_rows();
        self.smart_chips();
    }

    pub fn smart_set(&mut self, field: &str, value: Value) {
        if let Some(rules) = self.rules() {
            rules[field] = value;
        }
        self.smart_chips();
    }

    pub fn smart_rule(&mut self, index: usize, field: &str, value: Value) {
        if let Some(rule) = self.rules().and_then(|r| r["rules"].get_mut(index)) {
            rule[field] = value;
        }
    }

    pub fn smart_service(&mut self, index: usize, x: f32, y: f32) {
        let lines = SERVICES.iter().map(|service| {
            Line::new(service_name(service), move |app| {
                app.smart_rule(index, "text", json!(service));
                app.smart_rows();
            })
        });
        self.open_menu(lines.collect(), x, y);
    }

    pub fn smart_remove(&mut self, index: usize) {
        if let Some(rules) = self.rules().and_then(|r| r["rules"].as_array_mut()).filter(|r| index < r.len()) {
            rules.remove(index);
        }
        self.smart_rows();
    }

    pub fn smart_add(&mut self, x: f32, y: f32) {
        let lines = RULES.iter().map(|(kind, before, after, number)| {
            Line::new(if number.is_some() { format!("{before} … {after}") } else { before.to_string() }, move |app| {
                let mut rule = json!({ "kind": kind });
                if let Some(n) = number {
                    rule["number"] = json!(n);
                }
                if *kind == "SERVICE" {
                    rule["text"] = json!(SERVICES[0]);
                }
                if let Some(rules) = app.rules().and_then(|r| r["rules"].as_array_mut()) {
                    rules.push(rule);
                }
                app.smart_rows();
            })
        });
        self.open_menu(lines.collect(), x, y);
    }

    // ---------------------------------------------------------------------------------------------------- the keyboard

    /// A key pressed anywhere in the window. True when it was a shortcut, and goes no further.
    #[allow(clippy::too_many_arguments)]
    pub fn key(&mut self, text: &str, control: bool, shift: bool, alt: bool, meta: bool, typing: bool, repeat: bool) -> bool {
        let over = self.win.global::<Over>();
        let Some(key) = named(text, control, shift) else { return false };
        if key == "Escape" {
            if over.get_menu_open() {
                over.set_menu_open(false);
            } else if typing {
                return false;
            } else if !over.get_dialog().is_empty() {
                self.answer(false);
            } else if !over.get_pop().is_empty() {
                over.set_pop("".into());
            } else if self.win.global::<crate::Go>().get_side_open() {
                self.win.global::<crate::Go>().set_side_open(false);
            } else if !repeat {
                self.back();
            }
            return true;
        }
        // While a dialog or a menu asks something, the keys are its own.
        if over.get_menu_open() || !over.get_dialog().is_empty() || meta || !self.state.connected {
            return false;
        }
        if alt {
            let back = key == "Left" && !control && !shift && !typing;
            if back && !repeat {
                self.back();
            }
            return back;
        }
        // A question mark is one however it is typed: not every keyboard has it on Shift.
        let shift = shift || key == "Questionmark";
        let Some(act) = act(&key, Held { command: control, shift }, typing) else { return false };
        // The box takes what is pasted while it is written in.
        if act == Act::PasteLink && typing {
            return false;
        }
        if !repeat || repeats(act) {
            self.run(act);
        }
        true
    }

    fn run(&mut self, act: Act) {
        match act {
            Act::Send(command) => self.send(command, json!({})),
            Act::Like => {
                if let Some(track) = self.state.current().cloned() {
                    self.with_track("like", &track);
                }
            }
            Act::Seek(by) => {
                let to = (self.state.position_ms() as i64 + by).clamp(0, self.state.playback.duration_ms.max(1) as i64);
                self.seek(to as u64);
            }
            Act::Volume(by) => self.set_volume(self.state.playback.volume + by),
            Act::Boost(by) => {
                let now = f64::from(self.state.playback.volume_boost_percent.max(100));
                self.send("boostPercent", json!({ "percent": (now + by).clamp(100.0, 1000.0) }));
            }
            Act::Go(page) => self.go(page as i32),
            Act::Search => {
                let find = self.win.global::<Find>();
                find.set_caret_wanted(self.page() != Page::Search);
                find.set_caret(find.get_caret().wrapping_add(1));
                self.go(Page::Search as i32);
            }
            Act::Show(panel) => self.toggle_panel(if panel == Panel::Lyrics { 1 } else { 0 }),
            Act::PasteLink => self.after.push(Box::new(|win| win.invoke_paste())),
            Act::Help => self.show_keys(),
        }
    }
}

fn pin_words(pinned: bool) -> &'static str {
    if pinned { "Unpin" } else { "Pin to the top" }
}

fn rename(title: String, hint: String, fields: Value) -> Line {
    Line::new("Rename…", move |app| app.ask_name("Rename", &hint, "Rename", &title, "renamePlaylist", fields))
}

fn delete(title: String, detail: String, fields: Value) -> Line {
    Line::new("Delete…", move |app| app.open_dialog("sure", &format!("Delete “{title}”?"), &detail, "Delete", "", Ask::Sure { command: "deletePlaylist", fields }))
}

fn chip(title: &str, on: bool) -> Choice {
    Choice { name: "".into(), title: title.into(), on, about: "".into(), icon: -1 }
}

fn rule_row(rule: &Value) -> Rule {
    let kind = rule["kind"].as_str().unwrap_or_default();
    // One a newer Noctorium has is shown by its name, and kept as it is.
    let (_, before, after, number) = RULES.iter().find(|r| r.0 == kind).copied().unwrap_or((kind, kind, "", None));
    let text = rule["text"].as_str();
    Rule {
        before: before.into(),
        after: after.into(),
        number: rule["number"].as_i64().unwrap_or(0) as i32,
        numbered: number.is_some(),
        artist: kind == "ARTIST",
        service: if kind == "SERVICE" { service_name(text.unwrap_or(SERVICES[0])) } else { "" }.into(),
        text: text.unwrap_or_default().into(),
    }
}

/// The name `KEYS` has for a key, from what Slint says was typed with it.
fn named(text: &str, control: bool, shift: bool) -> Option<String> {
    let mut chars = text.chars();
    let (c, None) = (chars.next()?, chars.next()) else { return None };
    let special = [(Key::Escape, "Escape"), (Key::LeftArrow, "Left"), (Key::RightArrow, "Right"), (Key::UpArrow, "Up"), (Key::DownArrow, "Down")];
    if let Some((_, name)) = special.into_iter().find(|(key, _)| char::from(*key) == c) {
        return Some(name.into());
    }
    Some(match c {
        ' ' => "Space".into(),
        '.' => "Period".into(),
        // Shift and the full stop's key, on most keyboards.
        '>' | ':' if control && shift => "Period".into(),
        '/' => "Slash".into(),
        '?' => "Questionmark".into(),
        c if c.is_alphanumeric() => c.to_uppercase().collect(),
        _ => return None,
    })
}

fn written(held: Held, key: &str) -> String {
    if held.shift && !held.command && key == "Slash" {
        return "?".into();
    }
    let key = match key {
        "Period" => ".",
        "Slash" => "/",
        key => key,
    };
    let command = if cfg!(target_os = "macos") { "Cmd+" } else { "Ctrl+" };
    format!("{}{}{key}", if held.command { command } else { "" }, if held.shift { "Shift+" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shortcut_is_a_key_this_window_hears() {
        for (_, title, chords, wanted) in KEYS {
            for (held, name) in *chords {
                let typed = match *name {
                    "Space" => " ".to_string(),
                    "Left" => char::from(Key::LeftArrow).to_string(),
                    "Right" => char::from(Key::RightArrow).to_string(),
                    "Up" => char::from(Key::UpArrow).to_string(),
                    "Down" => char::from(Key::DownArrow).to_string(),
                    "Period" => if held.shift { ">" } else { "." }.to_string(),
                    "Slash" => if held.shift { "?" } else { "/" }.to_string(),
                    letter => if held.shift { letter.to_string() } else { letter.to_lowercase() },
                };
                let heard = named(&typed, held.command, held.shift).expect(title);
                assert_eq!(act(&heard, *held, false), Some(*wanted), "{title}");
            }
        }
        assert_eq!(named("", false, false), None);
        assert_eq!(written(Held { command: true, shift: true }, "Period"), if cfg!(target_os = "macos") { "Cmd+Shift+." } else { "Ctrl+Shift+." });
    }
}
