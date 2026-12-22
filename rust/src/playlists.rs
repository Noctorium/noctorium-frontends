//! What can be done to a playlist, as the app's own menus have it: play, pin, rename, delete, put its songs in another
//! order, and the rules of a smart one. What needs a word or a yes first asks for it in a dialog over the page.

use crate::app::{labelled, View};
use crate::look;
use crate::widgets::{chip, is_artist, primary, rows, secondary, track_row};
use crate::{keys, marks};
use eframe::egui::{self, vec2, RichText, Sense, Stroke, Ui};
use noctorium_client::parts::{LocalPlaylist, Playlist, Track};
use noctorium_client::State;
use serde_json::{json, Value};

pub enum Dialog {
    /// Asks for a name, and sends `command` with it as `title` beside `fields`.
    Name { heading: String, hint: String, yes: &'static str, text: String, command: &'static str, fields: Value },
    /// Asks whether to go ahead with what cannot be taken back.
    Sure { heading: String, detail: String, yes: &'static str, command: &'static str, fields: Value },
    /// A smart playlist's rules: a new one's with its name, or those of the playlist `of`.
    Smart { of: Option<String>, name: String, rules: Value },
    Keys,
}

pub fn rename(title: &str, hint: String, fields: Value) -> Dialog {
    Dialog::Name { heading: "Rename".into(), hint, yes: "Rename", text: title.into(), command: "renamePlaylist", fields }
}

pub fn delete(title: &str, detail: String, fields: Value) -> Dialog {
    Dialog::Sure { heading: format!("Delete “{title}”?"), detail, yes: "Delete", command: "deletePlaylist", fields }
}

/// The dialog that is open, over everything else.
pub fn show(ctx: &egui::Context, view: &mut View) {
    let Some(mut dialog) = view.dialog.take() else { return };
    let look = view.look;
    let mut open = true;
    let modal = egui::Modal::new(egui::Id::new("dialog")).frame(egui::Frame::new().fill(look.card).corner_radius(look::radius(18.0)).inner_margin(22).stroke(Stroke::new(1.0_f32, look.line))).show(ctx, |ui| {
        ui.set_width(if matches!(dialog, Dialog::Keys | Dialog::Smart { .. }) { 560.0 } else { 380.0 });
        let heading = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).font(look::bold(20.0)).color(look.text));
            ui.add_space(8.0);
        };
        match &mut dialog {
            Dialog::Name { heading: title, hint, yes, text, command, fields } => {
                heading(ui, title);
                if !hint.is_empty() {
                    ui.label(RichText::new(hint.as_str()).color(look.subtext));
                    ui.add_space(8.0);
                }
                let field = ui.add(egui::TextEdit::singleline(text).hint_text("Its name").char_limit(150).desired_width(f32::INFINITY).margin(vec2(12.0, 9.0)));
                first_focus(ui, &field);
                let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(14.0);
                let (go, no) = buttons(ui, view, yes);
                if (go || entered) && !text.trim().is_empty() {
                    fields["title"] = json!(text.trim());
                    view.send(command, fields.clone());
                    open = false;
                }
                open &= !no;
            }
            Dialog::Sure { heading: title, detail, yes, command, fields } => {
                heading(ui, title);
                ui.label(RichText::new(detail.as_str()).color(look.subtext));
                ui.add_space(14.0);
                let (go, no) = buttons(ui, view, yes);
                if go {
                    view.send(command, fields.clone());
                }
                open = !(go || no);
            }
            Dialog::Smart { of, name, rules } => {
                heading(ui, if of.is_some() { "Edit rules" } else { "New smart playlist" });
                smart(ui, view, of.is_none(), name, rules);
                ui.add_space(14.0);
                let (go, no) = buttons(ui, view, if of.is_some() { "Save" } else { "Make it" });
                if go {
                    match of {
                        Some(id) => view.send("setSmartRules", json!({ "localId": id, "rules": rules })),
                        None if name.trim().is_empty() => return,
                        None => view.send("createSmart", json!({ "title": name.trim(), "rules": rules })),
                    }
                }
                open = !(go || no);
            }
            Dialog::Keys => {
                heading(ui, "Keyboard shortcuts");
                egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| keys::sheet(ui, &look));
            }
        }
    });
    if open && !modal.should_close() {
        view.dialog = Some(dialog);
    }
}

/// The caret in `field` when its dialog opens.
fn first_focus(ui: &Ui, field: &egui::Response) {
    let id = egui::Id::new("dialog-focused");
    let frame = ui.ctx().cumulative_frame_nr();
    let last = ui.data(|d| d.get_temp::<u64>(id)).unwrap_or(0);
    ui.data_mut(|d| d.insert_temp(id, frame));
    if frame > last + 2 {
        field.request_focus();
    }
}

fn buttons(ui: &mut Ui, view: &View, yes: &str) -> (bool, bool) {
    ui.horizontal(|ui| (primary(ui, &view.look, yes).clicked(), secondary(ui, &view.look, "Cancel").clicked())).inner
}

// ---------------------------------------------------------------------------------------------- smart playlists

/// Each rule: its name on the wire, before and after its value, and the value a new one starts from.
const RULES: [(&str, &str, &str, Option<i64>); 10] = [
    ("LIKED", "Liked", "", None),
    ("NOT_LIKED", "Not liked", "", None),
    ("PLAYED_WITHIN_DAYS", "Played in the last", "days", Some(30)),
    ("NOT_PLAYED_WITHIN_DAYS", "Not played in the last", "days", Some(30)),
    ("NEW_WITHIN_DAYS", "First played in the last", "days", Some(7)),
    ("PLAYED_AT_LEAST", "Played at least", "times", Some(3)),
    ("SERVICE", "From the service", "", None),
    ("ARTIST", "By the artist", "", None),
    ("SHORTER_THAN_SECONDS", "Shorter than", "seconds", Some(150)),
    ("LONGER_THAN_SECONDS", "Longer than", "seconds", Some(360)),
];
const ORDERS: [(&str, &str); 5] = [("MOST_PLAYED", "Most played"), ("LAST_PLAYED", "Played most lately"), ("LONGEST_AGO", "Played longest ago"), ("RANDOM", "Shuffled"), ("TITLE", "By title")];
const SERVICES: [&str; 8] = ["YOUTUBE_MUSIC", "SOUNDCLOUD", "SPOTIFY", "BANDCAMP", "APPLE_MUSIC", "DEEZER", "TIDAL", "LOCAL"];

/// The ready-made ones the app offers.
fn ready_made() -> [(&'static str, Value); 6] {
    [
        ("On repeat", json!({ "rules": [{ "kind": "PLAYED_WITHIN_DAYS", "number": 30 }, { "kind": "PLAYED_AT_LEAST", "number": 3 }], "limit": 50 })),
        ("Forgotten likes", json!({ "rules": [{ "kind": "LIKED" }, { "kind": "NOT_PLAYED_WITHIN_DAYS", "number": 90 }], "order": "RANDOM" })),
        ("New to you", json!({ "rules": [{ "kind": "NEW_WITHIN_DAYS", "number": 7 }], "order": "LAST_PLAYED" })),
        ("Rediscover", json!({ "rules": [{ "kind": "PLAYED_AT_LEAST", "number": 3 }, { "kind": "NOT_PLAYED_WITHIN_DAYS", "number": 60 }], "order": "RANDOM" })),
        ("Short songs", json!({ "rules": [{ "kind": "SHORTER_THAN_SECONDS", "number": 150 }], "order": "RANDOM" })),
        ("Liked mix", json!({ "rules": [{ "kind": "LIKED" }], "limit": 100, "order": "RANDOM" })),
    ]
}

/// `rules` with what Noctorium leaves out for being at its default filled in.
pub fn full(rules: &Value) -> Value {
    json!({
        "rules": rules["rules"].as_array().cloned().unwrap_or_default(),
        "matchAll": rules["matchAll"].as_bool().unwrap_or(true),
        "limit": rules["limit"].as_i64().unwrap_or(50),
        "order": rules["order"].as_str().unwrap_or("MOST_PLAYED"),
    })
}

fn service_name(name: &str) -> &str {
    if name == "LOCAL" { "This computer" } else { marks::name(name) }
}

fn smart(ui: &mut Ui, view: &mut View, making: bool, name: &mut String, rules: &mut Value) {
    let look = view.look;
    let heading = |ui: &mut Ui, text: &str| {
        ui.add_space(8.0);
        ui.label(RichText::new(text).font(look::semibold(13.0)).color(look.text));
        ui.add_space(4.0);
    };
    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
    if making {
        let field = ui.add(egui::TextEdit::singleline(name).hint_text("Its name").char_limit(150).desired_width(f32::INFINITY).margin(vec2(12.0, 9.0)));
        first_focus(ui, &field);
        heading(ui, "Start from");
        ui.horizontal_wrapped(|ui| {
            for (title, made) in ready_made() {
                if chip(ui, &look, title, false).clicked() {
                    *name = title.into();
                    *rules = full(&made);
                }
            }
        });
    }
    heading(ui, "Songs that match");
    let all = rules["matchAll"].as_bool().unwrap_or(true);
    ui.horizontal(|ui| {
        for (label, value) in [("Every rule", true), ("Any rule", false)] {
            if chip(ui, &look, label, all == value).clicked() {
                rules["matchAll"] = json!(value);
            }
        }
    });
    let mut gone = None;
    for (at, rule) in rules["rules"].as_array_mut().into_iter().flatten().enumerate() {
        let kind = rule["kind"].as_str().unwrap_or_default().to_string();
        let Some((_, before, after, number)) = RULES.iter().find(|r| r.0 == kind) else { continue };
        ui.push_id(at, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(*before).color(look.text));
                if number.is_some() {
                    let mut value = rule["number"].as_i64().unwrap_or(0);
                    if ui.add(egui::DragValue::new(&mut value).range(0..=99_999)).changed() {
                        rule["number"] = json!(value);
                    }
                    ui.label(RichText::new(*after).color(look.text));
                } else if kind == "ARTIST" {
                    let mut text = rule["text"].as_str().unwrap_or_default().to_string();
                    if ui.add(egui::TextEdit::singleline(&mut text).hint_text("Name").char_limit(80).desired_width(200.0)).changed() {
                        rule["text"] = json!(text);
                    }
                } else if kind == "SERVICE" {
                    let now = rule["text"].as_str().unwrap_or("YOUTUBE_MUSIC").to_string();
                    egui::ComboBox::from_id_salt("service").selected_text(service_name(&now)).show_ui(ui, |ui| {
                        for service in SERVICES {
                            if ui.selectable_label(now == service, service_name(service)).clicked() {
                                rule["text"] = json!(service);
                            }
                        }
                    });
                }
                if ui.button("Remove").clicked() {
                    gone = Some(at);
                }
            });
        });
    }
    let list = rules["rules"].as_array_mut();
    if let Some(list) = list {
        if let Some(at) = gone {
            list.remove(at);
        }
        ui.menu_button("Add a rule", |ui| {
            for (kind, before, after, number) in RULES {
                let words = if number.is_some() { format!("{before} … {after}") } else { before.to_string() };
                if ui.button(words).clicked() {
                    let mut rule = json!({ "kind": kind });
                    if let Some(n) = number {
                        rule["number"] = json!(n);
                    }
                    if kind == "SERVICE" {
                        rule["text"] = json!("YOUTUBE_MUSIC");
                    }
                    list.push(rule);
                    ui.close();
                }
            }
        });
    }
    heading(ui, "At most");
    ui.horizontal_wrapped(|ui| {
        for n in [25, 50, 100, 200, 500] {
            if chip(ui, &look, &format!("{n} songs"), rules["limit"].as_i64() == Some(n)).clicked() {
                rules["limit"] = json!(n);
            }
        }
    });
    heading(ui, "In order");
    ui.horizontal_wrapped(|ui| {
        for (order, label) in ORDERS {
            if chip(ui, &look, label, rules["order"].as_str() == Some(order)).clicked() {
                rules["order"] = json!(order);
            }
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new("Chosen from the songs played on this computer and the songs in your playlists, again each time it is opened.").font(look::regular(12.0)).color(look.subtext));
}

// -------------------------------------------------------------------------------------------------------- menus

/// A service's playlist or an artist's, right-clicked anywhere it is shown.
pub fn menu(ui: &mut Ui, view: &mut View, state: &State, playlist: &Playlist) {
    let key = json!({ "key": playlist.key });
    if is_artist(playlist) {
        item(ui, "Open their page", || view.open_playlist(&playlist.key));
        item(ui, "Start their radio", || view.send("artistRadio", json!({ "name": playlist.title })));
    } else {
        item(ui, "Play", || view.send("playPlaylist", key.clone()));
        item(ui, "Shuffle", || view.send("playPlaylist", json!({ "key": playlist.key, "shuffle": true })));
        item(ui, "Open", || view.open_playlist(&playlist.key));
    }
    if state.library.playlists.iter().any(|p| p.key == playlist.key) {
        let pinned = state.library.pinned.contains(&playlist.key);
        item(ui, if pinned { "Unpin" } else { "Pin to the top" }, || view.send("togglePin", key.clone()));
    }
    if let Some(url) = playlist.source_url.clone().filter(|u| u.starts_with("https://")) {
        ui.separator();
        item(ui, "Copy link", || view.copy = Some(url.clone()));
        if ui.button(format!("Open on {}", marks::name(&playlist.provider))).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
            ui.close();
        }
    }
    if playlist.editable && !playlist.liked {
        let service = marks::name(&playlist.provider);
        ui.separator();
        item(ui, "Rename…", || view.dialog = Some(rename(&playlist.title, format!("Renamed on {service} too."), key.clone())));
        let public = playlist.is_public == Some(true);
        item(ui, if public { "Make private" } else { "Make public" }, || view.send("visibility", json!({ "key": playlist.key, "public": !public })));
        item(ui, "Delete…", || view.dialog = Some(delete(&playlist.title, format!("It is deleted from {service}, not only from here."), key.clone())));
    }
}

/// One of Noctorium's own playlists.
pub fn local_menu(ui: &mut Ui, view: &mut View, state: &State, local: &LocalPlaylist) {
    let (id, pin) = (json!({ "localId": local.id }), format!("local:{}", local.id));
    item(ui, "Play", || view.send("playLocal", json!({ "id": local.id })));
    item(ui, "Shuffle", || view.send("playLocal", json!({ "id": local.id, "shuffle": true })));
    item(ui, "Open", || view.open_local(&local.id));
    item(ui, if state.library.pinned.contains(&pin) { "Unpin" } else { "Pin to the top" }, || view.send("togglePin", json!({ "key": pin })));
    ui.separator();
    if let Some(rules) = &local.smart {
        item(ui, "Edit rules…", || view.dialog = Some(Dialog::Smart { of: Some(local.id.clone()), name: local.title.clone(), rules: full(rules) }));
    }
    item(ui, "Rename…", || view.dialog = Some(rename(&local.title, String::new(), id.clone())));
    item(ui, "Delete…", || view.dialog = Some(delete(&local.title, "Its songs stay wherever else they are.".into(), id.clone())));
}

/// A line of a menu, which closes once it is pressed.
pub fn item(ui: &mut Ui, text: &str, mut pressed: impl FnMut()) {
    if ui.button(text).clicked() {
        pressed();
        ui.close();
    }
}

// -------------------------------------------------------------------------------------------------------- songs

/// A playlist's songs. `within` names the playlist for the commands that change it, where it can be changed: then
/// each has a grip to drag it by, and its menu can take it out. The song clicked to play, if one was.
pub fn songs<'t>(ui: &mut Ui, view: &mut View, state: &State, tracks: &'t [Track], within: Option<Value>) -> Option<&'t Track> {
    let look = view.look;
    let mut picked = None;
    let mut moved = None;
    view.within = within;
    rows(ui, tracks.len(), 74.0, |ui, index| {
        let track = &tracks[index];
        let row = ui
            .horizontal(|ui| {
                if view.within.is_some() {
                    let (rect, grip) = ui.allocate_exact_size(vec2(16.0, 64.0), Sense::drag());
                    if ui.is_rect_visible(rect) {
                        crate::bars::icon_at(ui, rect, 18.0, crate::icons::Icon::Grip, if grip.hovered() || grip.dragged() { look.text } else { look.subtext });
                    }
                    labelled(&grip, "Move this song");
                    grip.dnd_set_drag_payload(index);
                    grip.on_hover_cursor(egui::CursorIcon::Grab);
                }
                if track_row(ui, view, state, track, Some(index + 1)) {
                    picked = Some(track);
                }
            })
            .response;
        if view.within.is_some() {
            let rect = row.rect;
            // Dragged over this one, it would land here.
            if let Some(from) = row.dnd_hover_payload::<usize>() {
                let y = if *from < index { rect.bottom() } else { rect.top() };
                ui.painter().hline(rect.x_range(), y, Stroke::new(2.0_f32, look.accent));
            }
            if let Some(from) = row.dnd_release_payload::<usize>().filter(|from| **from != index) {
                moved = Some((*from, index));
            }
        }
    });
    if let (Some((from, to)), Some(mut fields)) = (moved, view.within.take()) {
        fields["from"] = json!(from);
        fields["to"] = json!(to);
        view.send("movePlaylistTrack", fields);
    }
    view.within = None;
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_left_at_their_defaults_are_filled_in() {
        let rules = full(&json!({ "rules": [{ "kind": "LIKED" }], "order": "RANDOM" }));
        assert_eq!(rules, json!({ "rules": [{ "kind": "LIKED" }], "matchAll": true, "limit": 50, "order": "RANDOM" }));
        for (_, made) in ready_made() {
            for rule in full(&made)["rules"].as_array().unwrap() {
                let known = RULES.iter().find(|r| Some(r.0) == rule["kind"].as_str()).expect("a rule the dialog can draw");
                assert_eq!(known.3.is_some(), rule["number"].is_i64());
            }
        }
    }
}
