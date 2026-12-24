//! Your Noctorium account, the people on it, and listening together. Signing in, passwords and two-step codes stay in
//! Noctorium's own window.

use crate::app::{Page, View};
use crate::look;
use crate::widgets::{chip, empty, page_heading, primary, secondary, section_heading};
use eframe::egui::{self, vec2, Align, Color32, Layout, Rect, RichText, Ui};
use noctorium_client::State;
use serde_json::{json, Value};
use std::time::Duration;

fn part(state: &State, name: &str) -> Value {
    state.raw.get(name).cloned().unwrap_or(Value::Null)
}

fn text<'v>(of: &'v Value, key: &str) -> &'v str {
    of[key].as_str().unwrap_or_default()
}

fn on(of: &Value, key: &str) -> bool {
    of[key].as_bool().unwrap_or(false)
}

/// A card across the page: what it is on the left, and what can be done on the right.
fn card(ui: &mut Ui, view: &mut View, title: &str, detail: &str, picture: Option<(&str, &str)>, right: impl FnOnce(&mut Ui, &mut View)) {
    let look = view.look;
    egui::Frame::new().fill(look.card).corner_radius(look::radius(14.0)).inner_margin(14).show(ui, |ui| {
        ui.set_width(ui.available_width().min(820.0));
        ui.horizontal(|ui| {
            if let Some((url, name)) = picture {
                crate::app::face(ui, view, url, name, 40.0);
                ui.add_space(6.0);
            }
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 390.0).max(160.0));
                ui.label(RichText::new(title).font(look::semibold(14.0)).color(look.text));
                if !detail.is_empty() {
                    ui.label(RichText::new(detail).font(look::regular(12.0)).color(look.subtext));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| right(ui, view));
        });
    });
    ui.add_space(10.0);
}

/// A box whose text starts from what Noctorium has, and its button, which hands over what was written.
fn field(ui: &mut Ui, view: &View, name: &str, now: &str, hint: &str, button: &str) -> Option<String> {
    let id = egui::Id::new(("field", name));
    let mut words = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| now.to_string());
    let pressed = secondary(ui, &view.look, button).clicked();
    let field = ui.add(egui::TextEdit::singleline(&mut words).hint_text(hint).char_limit(80).desired_width(180.0).margin(vec2(10.0, 7.0)));
    crate::app::labelled(&field, name);
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let given = ((pressed || entered) && !words.trim().is_empty() && words.trim() != now).then(|| words.trim().to_string());
    // Kept while it differs, so that a change made elsewhere shows.
    ui.data_mut(|d| if given.is_some() || words == now { d.remove::<String>(id) } else { d.insert_temp(id, words) });
    given
}

// ------------------------------------------------------------------------------------------------- your account

pub fn account(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let account = part(state, "account");
    ui.add_space(28.0);
    page_heading(ui, &look, "Your account", "What you listen to, on every device you sign in on.");
    ui.add_space(14.0);
    if !on(&account, "signedIn") {
        card(ui, view, "Not signed in", "A Noctorium account keeps your stats, likes and people together. Signing in happens in Noctorium's own window.", None, |ui, view| {
            if primary(ui, &view.look, "Sign in in Noctorium").clicked() {
                view.send("showWindow", json!({ "page": "account" }));
            }
        });
        return;
    }
    let name = text(&account, "name").to_string();
    let username = text(&account, "username").to_string();
    let about = format!("{} songs · {:.0} hours", account["streams"].as_u64().unwrap_or(0), account["hours"].as_f64().unwrap_or(0.0));
    let line = if username.is_empty() { about } else { format!("@{username} · {about}") };
    card(ui, view, &name, &line, Some((text(&account, "avatar"), &name)), |ui, view| {
        if secondary(ui, &view.look, "Manage in Noctorium").on_hover_text("Its picture, password, two-step sign-in and signing out").clicked() {
            view.send("showWindow", json!({ "page": "account" }));
        }
    });
    if let Some(error) = account["profileError"].as_str() {
        ui.label(RichText::new(error).color(look.error));
        ui.add_space(10.0);
    }
    card(ui, view, "Name", "What people see.", None, |ui, view| {
        if let Some(name) = field(ui, view, "Name", &name, "Your name", "Save") {
            view.send("noctoriumProfile", json!({ "action": "name", "name": name }));
        }
    });
    if username.is_empty() {
        return;
    }
    card(ui, view, "Username", "How people find you.", None, |ui, view| {
        if let Some(username) = field(ui, view, "Username", &username, "Username", "Save") {
            view.send("noctoriumProfile", json!({ "action": "username", "username": username }));
        }
    });
    let private = on(&account, "private");
    let detail = if private { "Only friends see the rest of your profile. People can still find you." } else { "Public: everyone on Noctorium sees your profile." };
    card(ui, view, "Private profile", detail, None, |ui, view| {
        if crate::settings::switch(ui, &view.look, private, "Private profile") {
            view.send("noctoriumProfile", json!({ "action": "privacy", "private": (!private).to_string() }));
        }
    });
    ui.add_space(14.0);
    section_heading(ui, &look, "People", Some("Follow each other and you are friends."));
    let people = part(state, "people");
    ui.horizontal(|ui| {
        let box_ = ui.add(egui::TextEdit::singleline(&mut view.people).hint_text("Find people by @username or name").char_limit(60).desired_width(320.0).margin(vec2(12.0, 9.0)));
        if box_.changed() {
            view.send("peopleSearch", json!({ "query": view.people }));
        }
        if !on(&people, "searching") {
            for (id, label) in [("friends", "Friends"), ("followers", "Followers"), ("following", "Following")] {
                if chip(ui, &look, &format!("{label} {}", account[id].as_u64().unwrap_or(0)), text(&people, "list") == id).clicked() {
                    view.people.clear();
                    view.send("peopleList", json!({ "list": id }));
                }
            }
        }
    });
    ui.add_space(14.0);
    // The list is asked for when the page is opened, as the web page asks for it.
    if view.fresh {
        view.send("peopleList", json!({ "list": "friends" }));
    }
    people_found(ui, view, &people);
}

/// The people found or listed, and the one opened with what they listen to. Search's Users shows it too.
pub fn people_found(ui: &mut Ui, view: &mut View, people: &Value) {
    let look = view.look;
    if let Some(error) = people["error"].as_str() {
        ui.label(RichText::new(error).color(look.error));
        ui.add_space(8.0);
    }
    if people["opened"].is_object() {
        person(ui, view, &people["opened"], true);
        listening(ui, view, &people["opened"]);
    }
    let found = people["found"].as_array().map(Vec::as_slice).unwrap_or_default();
    if on(people, "loading") {
        ui.spinner();
    } else if found.is_empty() && people["error"].is_null() {
        ui.label(RichText::new(text(people, "nobody")).color(look.subtext));
    }
    for one in found {
        person(ui, view, one, false);
    }
}

fn person(ui: &mut Ui, view: &mut View, person: &Value, opened: bool) {
    let (name, username) = (text(person, "name"), json!({ "username": person["username"] }));
    let about = if opened { text(person, "about") } else { "" };
    let line = [text(person, "line"), about].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    card(ui, view, name, &line, Some((text(person, "avatar"), name)), |ui, view| {
        let look = view.look;
        let follow = text(person, "followLabel");
        let pressed = if on(person, "following") { secondary(ui, &look, follow) } else { primary(ui, &look, follow) };
        if pressed.clicked() {
            view.send("personFollow", username.clone());
        }
        if on(person, "followsYou") && secondary(ui, &look, "Remove follower").on_hover_text("They stop following you").clicked() {
            view.send("personRemove", username.clone());
        }
        if secondary(ui, &look, if opened { "Close" } else { "Open" }).clicked() {
            view.send(if opened { "personClose" } else { "personOpen" }, username.clone());
        }
    });
}

/// What an opened profile's owner plays now and played last, where they let it be seen; asked again every 15 seconds.
fn listening(ui: &mut Ui, view: &mut View, person: &Value) {
    let look = view.look;
    let id = egui::Id::new("person-asked");
    let now = ui.input(|i| i.time);
    let asked = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(now);
    if now - asked >= 15.0 {
        view.send("personOpen", json!({ "username": person["username"] }));
    }
    ui.data_mut(|d| d.insert_temp(id, if !(0.0..15.0).contains(&(now - asked)) { now } else { asked }));
    ui.ctx().request_repaint_after(Duration::from_secs(15));
    if person["visible"].as_bool() == Some(false) {
        return;
    }
    let Some(plays) = person["recentPlays"].as_array() else {
        ui.label(RichText::new(format!("{} keeps what they listen to to themselves.", text(person, "name"))).color(look.subtext));
        ui.add_space(12.0);
        return;
    };
    let now = &person["nowPlaying"];
    if now.is_object() {
        let (title, artist) = (text(now, "title"), text(now, "artist"));
        card(ui, view, title, &format!("{artist} · playing now"), Some((text(now, "artworkUrl"), title)), |ui, view| {
            if secondary(ui, &view.look, "Play it here").clicked() {
                view.send("searchKind", json!({ "kind": "MUSIC" }));
                view.search = format!("{artist} {title}").trim().to_string();
                view.send("search", json!({ "query": view.search }));
                view.page = Page::Search;
            }
        });
    }
    if !plays.is_empty() {
        ui.label(RichText::new("Recently played").font(look::semibold(13.0)).color(look.text));
        for play in plays {
            ui.label(RichText::new(format!("{} · {}", text(play, "title"), text(play, "artist"))).font(look::regular(13.0)).color(look.subtext));
        }
        ui.add_space(14.0);
    }
}

// --------------------------------------------------------------------------------------------- listening together

pub fn together(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let room = part(state, "together");
    ui.add_space(28.0);
    page_heading(ui, &look, "Listen together", text(&room, "says"));
    ui.add_space(14.0);
    if let Some(message) = room["message"].as_str() {
        ui.label(RichText::new(message).color(look.accent));
        ui.add_space(10.0);
    }
    let busy = on(&room, "busy");
    if room["code"].is_null() {
        if !on(&part(state, "account"), "signedIn") {
            card(ui, view, "Sign in to listen together", "Rooms are for people with a Noctorium account.", None, |ui, view| {
                if primary(ui, &view.look, "Sign in in Noctorium").clicked() {
                    view.send("showWindow", json!({ "page": "account" }));
                }
            });
            return;
        }
        card(ui, view, "Start a room", "What is playing now comes with you.", None, |ui, view| {
            if busy {
                ui.spinner();
            } else if primary(ui, &view.look, "Start").clicked() {
                view.send("startRoom", json!({}));
            }
        });
        card(ui, view, "Join a room", "Its code, or its link.", None, |ui, view| {
            if let Some(code) = field(ui, view, "Room code", "", "Room code or link", "Join").filter(|_| !busy) {
                view.send("joinRoom", json!({ "code": code }));
            }
        });
        return;
    }
    let link = text(&room, "link").to_string();
    card(ui, view, text(&room, "code"), "The room's code", None, |ui, view| {
        if secondary(ui, &view.look, "Leave").clicked() {
            view.send("leaveRoom", json!({}));
        }
        if !link.is_empty() && primary(ui, &view.look, "Copy link").clicked() {
            view.copy = Some(link.clone());
        }
    });
    if on(&room, "isHost") {
        for (title, detail, key, command) in [
            ("Everyone has the controls", "Off: only you can play, pause and skip. Anyone can still add songs.", "everyone", "roomForEveryone"),
            ("Party", "Friends with a Noctorium account add songs from their phone's browser, no app needed.", "party", "roomParty"),
        ] {
            let is = on(&room, key);
            card(ui, view, title, detail, None, |ui, view| {
                if crate::settings::switch(ui, &view.look, is, title) {
                    view.send(command, json!({ "on": !is }));
                }
            });
        }
    }
    if let Some(link) = room["partyLink"].as_str() {
        ui.horizontal(|ui| {
            qr(ui, link, 168.0);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.add_space(50.0);
                ui.label(RichText::new("Scan to add songs").font(look::semibold(15.0)).color(look.text));
                ui.label(RichText::new(link.trim_start_matches("https://")).color(look.subtext));
            });
        });
        ui.add_space(14.0);
    }
    section_heading(ui, &look, "Listening", None);
    let members = room["members"].as_array().map(Vec::as_slice).unwrap_or_default();
    if members.is_empty() {
        empty(ui, &look, "Nobody yet", "Send them the link.");
    }
    for member in members {
        card(ui, view, text(member, "name"), if on(member, "host") { "Host" } else { "" }, Some((text(member, "avatar"), text(member, "name"))), |_, _| {});
    }
}

/// `link` as a QR code, dark on light as a phone's camera reads best.
fn qr(ui: &mut Ui, link: &str, side: f32) {
    let Ok(code) = qrcodegen::QrCode::encode_text(link, qrcodegen::QrCodeEcc::Medium) else { return };
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), egui::Sense::hover());
    crate::app::labelled(&response, "QR code for the party's page");
    ui.painter().rect_filled(rect, 8.0, Color32::WHITE);
    // Whole pixels to a square, or thin light lines show between them.
    let scale = ui.ctx().pixels_per_point();
    let square = ((side * scale) / (code.size() + 6) as f32).floor() / scale;
    let start = rect.center() - vec2(square, square) * code.size() as f32 / 2.0;
    let start = egui::pos2((start.x * scale).round() / scale, (start.y * scale).round() / scale);
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                ui.painter().rect_filled(Rect::from_min_size(start + vec2(x as f32, y as f32) * square, vec2(square, square)), 0.0, Color32::BLACK);
            }
        }
    }
}
