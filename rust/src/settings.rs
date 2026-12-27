//! Settings, inside this window: every one the wire carries that is safe to change from here, in groups and searchable.
//! What they are is the client crate's `desktop::settings`; here they are drawn.
//! Signing in stays in Noctorium's own window, so no password or cookie passes through here.

use crate::app::{labelled, View};
use crate::look::{self, Look};
use crate::widgets::{chip, primary, secondary, title};
use crate::{bars, now};
use eframe::egui::{self, vec2, Align, Layout, RichText, Sense, Stroke, Ui};
use noctorium_client::desktop::settings::{accounts as signed_in, bar_has, change, clock, minute_of, options, wanted, Kind::*, Setting, GROUPS, LOOK, PARTS, SETTINGS};
use noctorium_client::desktop::settings::Own as Shape;
use noctorium_client::State;
use serde_json::{json, Value};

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
            Own(shape) => {
                ui.add_space(8.0);
                let draw = match shape {
                    Shape::Themes => themes,
                    Shape::Colours => own_colours,
                    Shape::SavedThemes => own_themes,
                    Shape::Looks => looks,
                    Shape::PlayerBar => player_bar,
                    Shape::BarButtons => bar_buttons,
                    Shape::Layouts => layouts,
                    Shape::Hybrid => hybrid,
                    Shape::EmptyCache => empty_cache,
                    Shape::Accounts => accounts,
                    Shape::Version => version,
                };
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

/// The chips of a setting chosen among a few, and which was pressed.
fn chosen(ui: &mut Ui, look: &Look, setting: &Setting, raw: &Value, now: &Value) -> Option<Value> {
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (value, title, about) in options(setting, raw) {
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
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for button in raw["desktop"]["buttons"].as_array().into_iter().flatten() {
            let name = button["name"].as_str().unwrap_or_default();
            let on = bar_has(raw, name);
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
    let rows = signed_in(raw, state.raw.get("account").unwrap_or(&Value::Null));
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
