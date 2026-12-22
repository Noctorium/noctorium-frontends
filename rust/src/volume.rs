//! The volume: the speaker in the player, what it opens, and the shapes and styles Noctorium draws it in (Base's
//! `VolumeLook`, from the settings part's `more.volume`).

use crate::app::{icon_button, labelled, View};
use crate::icons::Icon;
use crate::look::{self, hex, Look};
use crate::widgets::chip_with;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2};
use noctorium_client::State;
use serde_json::{json, Value};

/// How the volume is shown, as the wire says it.
struct VolumeLook<'a> {
    shape: &'a str,
    style: &'a str,
    opens: &'a str,
    percentage: bool,
    mute: bool,
    boost: bool,
    speed: bool,
    quick: bool,
    scroll: bool,
    step: i32,
}

fn volume_look(state: &State) -> VolumeLook<'_> {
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

/// The page's own look in a volume style's colours: what it lies on, what is written on it and what is lit.
fn styled(look: &Look, style: &str) -> Look {
    let set = |face: &str, edge: &str, text: &str, quiet: &str, lit: Option<&str>, track: &str| {
        let c = |v: &str| hex(v, look.card);
        Look { page: c(face), card: c(track), panel: c(face), line: c(edge), text: c(text), subtext: c(quiet), accent: lit.map_or(look.accent, c), raised: c(track), ..*look }
    };
    match style {
        "NEON" => set("#050507", "#1c1a24", "#f6f4ff", "#a9a4b8", None, "#1c1a24"),
        "RETRO" => set("#c0c0c0", "#808080", "#000000", "#3a3a3a", Some("#000080"), "#ffffff"),
        "STUDIO" => set("#2a2d31", "#4a4f55", "#f1f3f5", "#b5bbc2", Some("#4ade80"), "#15171a"),
        "PAPER" => set("#f7f3ea", "#d8cfbc", "#2b2620", "#6b6156", Some("#8a4b2a"), "#e3dac7"),
        "TERMINAL" => set("#020602", "#1b5e20", "#b9f6ca", "#69c77d", Some("#00e676"), "#0b2a12"),
        // Glass and the cover's colours lie on the card itself: the theme's accent already follows the cover where asked.
        _ => Look { page: look.card, ..*look },
    }
}

/// What a level is lit in: a studio fader goes from green to amber to red.
fn lit(look: &Look, style: &str, level: f32) -> Color32 {
    match style {
        "STUDIO" if level > 0.9 => Color32::from_rgb(0xff, 0x52, 0x52),
        "STUDIO" if level > 0.7 => Color32::from_rgb(0xff, 0xc5, 0x3d),
        _ => look.accent,
    }
}

fn speaker(state: &State) -> Icon {
    let volume = state.playback.volume;
    if state.playback.muted || volume <= 0.0 { Icon::Mute } else if volume < 0.5 { Icon::VolumeLow } else { Icon::Volume }
}

/// How wide the speaker is with what stands beside it.
pub fn width(state: &State, size: f32) -> f32 {
    size + if volume_look(state).opens == "INLINE" { 96.0 } else { 0.0 }
}

/// The speaker: opens the volume on a click or when pointed at, or mutes with a slider beside it, as chosen.
pub fn button(ui: &mut Ui, view: &mut View, state: &State, size: f32) {
    let look = view.look;
    let how = volume_look(state);
    let boost = state.playback.volume_boost_percent;
    let boosted = boost > 100;
    let hint = if state.playback.muted { "Volume, muted".to_string() } else if boosted { format!("Volume, boosted to {boost}%") } else { "Volume".into() };
    let speaker = icon_button(ui, &look, speaker(state), size, boosted, &hint);
    if speaker.hovered() && how.scroll {
        let notches = ui.input(|i| i.raw_scroll_delta.y);
        if notches != 0.0 {
            view.send("volume", json!({ "value": stepped(state.playback.volume, how.step, notches.signum() as i32) }));
        }
    }
    speaker.context_menu(|ui| popover(ui, view, state));
    let popup = egui::Popup::from_toggle_button_response(&speaker)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::TOP_END)
        .gap(8.0);
    match how.opens {
        "INLINE" => {
            if speaker.clicked() {
                view.send("mute", json!({}));
            }
            let shape = if matches!(how.shape, "PILL" | "STEPS") { how.shape } else { "CARD" };
            let colours = if how.style == "THEME" { look } else { styled(&look, how.style) };
            face(ui, view, state, &colours, shape, how.style, vec2(88.0, 26.0));
        }
        "HOVER" => {
            if speaker.clicked() {
                view.send("mute", json!({}));
            }
            let id = speaker.id.with("volume-open");
            let was = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
            let shown = popup.open(speaker.hovered() || was).show(|ui| popover(ui, view, state));
            let over = shown.is_some_and(|s| ui.rect_contains_pointer(s.response.rect.expand(12.0)) || ui.input(|i| i.pointer.hover_pos().is_some_and(|p| s.response.rect.expand(12.0).contains(p))));
            ui.data_mut(|d| d.insert_temp(id, speaker.hovered() || over));
        }
        _ => {
            popup.show(|ui| popover(ui, view, state));
        }
    }
}

/// What the speaker opens: the volume in its shape, mute, quick levels, the boost and the speed, whichever are wanted.
fn popover(ui: &mut Ui, view: &mut View, state: &State) {
    let page = view.look;
    let how = volume_look(state);
    let colours = styled(&page, how.style);
    let muted = state.playback.muted;
    let level = if muted { 0.0 } else { state.playback.volume };
    let figure = if muted { "Muted".to_string() } else { format!("{}%", (level * 100.0).round()) };
    ui.set_width(236.0);
    ui.label(RichText::new("Volume").font(look::semibold(13.0)).color(page.text));
    egui::Frame::new().fill(if how.style == "THEME" { Color32::TRANSPARENT } else { colours.page }).corner_radius(look::radius(12.0)).inner_margin(if how.style == "THEME" { 0 } else { 10 }).show(ui, |ui| {
        let plain = matches!(how.shape, "CARD" | "PILL" | "STEPS");
        let row = |ui: &mut Ui, view: &mut View, with_face: bool| {
            ui.horizontal(|ui| {
                if (how.mute || muted) && icon_button(ui, &colours, speaker(state), 32.0, muted, if muted { "Unmute" } else { "Mute" }).clicked() {
                    view.send("mute", json!({}));
                }
                if with_face {
                    let room = ui.available_width() - if how.percentage { 48.0 } else { 0.0 };
                    face(ui, view, state, &colours, how.shape, how.style, vec2(room, if how.shape == "CARD" { 28.0 } else { 34.0 }));
                }
                if how.percentage && !matches!(how.shape, "DIAL" | "NUMBER") {
                    ui.label(RichText::new(&figure).font(look::regular(12.0)).color(colours.subtext));
                }
            });
        };
        if plain {
            row(ui, view, true);
        } else {
            let size = match how.shape {
                "DIAL" => vec2(148.0, 148.0),
                "VERTICAL" => vec2(44.0, 160.0),
                _ => vec2(200.0, 64.0),
            };
            ui.vertical_centered(|ui| face(ui, view, state, &colours, how.shape, how.style, size));
            row(ui, view, false);
        }
    });
    if how.quick {
        ui.horizontal(|ui| {
            for level in [25, 50, 75, 100] {
                let on = !muted && (state.playback.volume * 100.0).round() as i32 == level;
                if chip_with(ui, &page, None, &format!("{level}%"), on, 28.0).clicked() {
                    view.send("volume", json!({ "value": level as f32 / 100.0 }));
                }
            }
        });
    }
    let boost = state.playback.volume_boost_percent.max(100);
    if how.boost || boost > 100 {
        ui.separator();
        ui.horizontal(|ui| {
            if chip_with(ui, &page, Some(Icon::Boost), "Boost", boost > 100, 30.0).clicked() {
                view.send("boost", json!({}));
            }
            if boost > 100 {
                ui.label(RichText::new(format!("{boost}%")).font(look::regular(12.0)).color(page.subtext));
            }
        });
        if boost > 100 {
            let mut wanted = boost as f32;
            ui.spacing_mut().slider_width = 220.0;
            let slider = ui.add(egui::Slider::new(&mut wanted, 100.0..=1000.0).step_by(10.0).show_value(false));
            if slider.changed() {
                view.send("boostPercent", json!({ "percent": wanted }));
            }
            if boost > 200 {
                ui.label(RichText::new("Mind your ears and your speakers.").font(look::regular(11.0)).color(page.error));
            }
        }
    }
    if how.speed {
        ui.separator();
        speeds(ui, view, state);
    }
}

/// The speeds a song can be played at.
pub fn speeds(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    let now = state.settings.playback_speed;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for speed in [0.5f32, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0] {
            if chip_with(ui, &look, None, &format!("{speed}×"), (now - speed).abs() < 0.01, 28.0).clicked() {
                view.send("speed", json!({ "value": speed }));
            }
        }
    });
}

const DIAL_FROM: f32 = 135.0;
const DIAL_ROUND: f32 = 270.0;

/// Where on the dial a point is, the gap at its foot belonging to the nearer end.
fn turned(from_middle: Vec2) -> f32 {
    let round = (from_middle.y.atan2(from_middle.x).to_degrees() - DIAL_FROM).rem_euclid(360.0);
    if round <= DIAL_ROUND { round / DIAL_ROUND } else if round < DIAL_ROUND + 45.0 { 1.0 } else { 0.0 }
}

/// The volume in one of its shapes: dragged, or moved by its own arrow keys, and read out as a slider is.
fn face(ui: &mut Ui, view: &mut View, state: &State, look: &Look, shape: &str, style: &str, size: Vec2) {
    let step = volume_look(state).step;
    let muted = state.playback.muted;
    // What is dragged now, rather than the last answer to it.
    let held = ui.id().with(("volume", shape));
    let dragged = ui.data(|d| d.get_temp::<f32>(held));
    let level = dragged.unwrap_or(if muted { 0.0 } else { state.playback.volume }).clamp(0.0, 1.0);
    if shape == "NUMBER" {
        ui.horizontal(|ui| {
            if icon_button(ui, look, Icon::Minus, 40.0, false, "Quieter").clicked() {
                view.send("volume", json!({ "value": stepped(level, step, -1) }));
            }
            let (rect, _) = ui.allocate_exact_size(vec2(size.x - 104.0, 56.0), Sense::hover());
            let text = if muted { "Muted".to_string() } else { format!("{}%", (level * 100.0).round()) };
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, look::bold(if muted { 24.0 } else { 34.0 }), lit(look, style, level));
            if icon_button(ui, look, Icon::Plus, 40.0, false, "Louder").clicked() {
                view.send("volume", json!({ "value": stepped(level, step, 1) }));
            }
        });
        return;
    }
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::slider(true, level as f64, "Volume"));
    let read = |p: Pos2| match shape {
        "VERTICAL" => 1.0 - (p.y - rect.top() - 12.0) / (rect.height() - 24.0),
        "DIAL" => turned(p - rect.center()),
        "STEPS" => ((p.x - rect.left()) / rect.width() * 10.0).ceil() / 10.0,
        "PILL" => (p.x - rect.left()) / rect.width(),
        _ => (p.x - rect.left() - 9.0) / (rect.width() - 18.0),
    };
    if response.is_pointer_button_down_on() {
        if let Some(wanted) = response.interact_pointer_pos().map(|p| (read(p).clamp(0.0, 1.0) * 100.0).round() / 100.0) {
            // Straight from one end of the dial to the other is a slip across the gap.
            let slip = shape == "DIAL" && dragged.is_some_and(|d| (d - wanted).abs() > 0.5);
            if !slip && dragged != Some(wanted) {
                ui.data_mut(|d| d.insert_temp(held, wanted));
                view.send("volume", json!({ "value": wanted }));
            }
        }
    } else if dragged.is_some() {
        ui.data_mut(|d| d.remove::<f32>(held));
    }
    if response.has_focus() {
        let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowLeft)));
        if up || down {
            view.send("volume", json!({ "value": stepped(level, step, if up { 1 } else { -1 }) }));
        }
    }
    let p = ui.painter();
    let (track, on) = (look.ink(0.2), lit(look, style, level));
    match shape {
        "VERTICAL" => {
            let (top, foot) = (rect.top() + 12.0, rect.bottom() - 12.0);
            let y = foot - (foot - top) * level;
            let x = rect.center().x;
            p.rect_filled(Rect::from_min_max(pos2(x - 3.0, top), pos2(x + 3.0, foot)), 3.0, track);
            p.rect_filled(Rect::from_min_max(pos2(x - 3.0, y), pos2(x + 3.0, foot)), 3.0, on);
            p.circle_filled(pos2(x, y), 9.0, on);
        }
        "DIAL" => {
            let middle = rect.center();
            let arc = |share: f32, colour| {
                let points = (0..=48).map(|i| middle + Vec2::angled((DIAL_FROM + DIAL_ROUND * share * i as f32 / 48.0).to_radians()) * 63.0).collect();
                p.add(Shape::line(points, Stroke::new(8.0_f32, colour)));
            };
            arc(1.0, track);
            if level > 0.0 {
                arc(level, on);
            }
            p.circle(middle, 48.0, look.raised, Stroke::new(1.0_f32, look.line));
            p.circle_filled(middle + Vec2::angled((DIAL_FROM + DIAL_ROUND * level).to_radians()) * 42.0, 3.5, on);
            p.text(middle, Align2::CENTER_CENTER, if muted { "Muted".into() } else { format!("{}", (level * 100.0).round()) }, look::bold(if muted { 16.0 } else { 24.0 }), look.text);
        }
        "STEPS" => {
            let pitch = rect.width() / 10.0;
            for i in 0..10 {
                let height = rect.height() * (0.22 + 0.078 * (i + 1) as f32);
                let bar = Rect::from_min_max(pos2(rect.left() + i as f32 * pitch + 1.5, rect.bottom() - height), pos2(rect.left() + (i + 1) as f32 * pitch - 1.5, rect.bottom()));
                p.rect_filled(bar, 2.0, if i < (level * 10.0).round() as i32 { lit(look, style, (i + 1) as f32 / 10.0) } else { track });
            }
        }
        "PILL" => {
            let round = rect.height() / 2.0;
            p.rect_filled(rect, round, track);
            let part = Rect::from_min_max(rect.min, pos2(rect.left() + rect.width() * level, rect.bottom()));
            // The whole pill lit and cut at the level, so its end is round only where the pill's is.
            p.with_clip_rect(part.intersect(ui.clip_rect())).rect_filled(rect, round, on);
        }
        _ => {
            let (from, to, y) = (rect.left() + 9.0, rect.right() - 9.0, rect.center().y);
            let x = from + (to - from) * level;
            p.rect_filled(Rect::from_min_max(pos2(from, y - 2.0), pos2(to, y + 2.0)), 2.0, track);
            p.rect_filled(Rect::from_min_max(pos2(from, y - 2.0), pos2(x, y + 2.0)), 2.0, on);
            p.circle_filled(pos2(x, y), if response.hovered() || dragged.is_some() { 8.0 } else { 7.0 }, on);
        }
    }
    labelled(&response, "Volume level");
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
        assert_eq!(turned(vec2(-1.0, 1.0)), 0.0);
        assert!((turned(vec2(0.0, -1.0)) - 0.5).abs() < 0.001);
        assert!((turned(vec2(1.0, 1.0)) - 1.0).abs() < 0.001);
        // Under the middle, on either side of the gap.
        assert_eq!(turned(vec2(0.1, 1.0)), 1.0);
        assert_eq!(turned(vec2(-0.1, 1.0)), 0.0);
    }
}
