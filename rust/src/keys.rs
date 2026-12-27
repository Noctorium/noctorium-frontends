//! The keyboard, with the chords the desktop app comes with (its `ShortcutAction`). The wire does not say which of
//! them somebody has changed, so here they are always these.

use crate::app::{Page, View};
use crate::look::{self, Look};
use crate::playlists::Dialog;
use eframe::egui::{self, Event, Key, Modifiers, RichText, Ui};
use noctorium_client::desktop::keys::{self as shared, repeats, Act, Held, KEYS};
use noctorium_client::State;
use serde_json::json;

/// What a press means, in egui's names for keys.
fn act(key: Key, m: Modifiers, focused: bool) -> Option<Act> {
    // Alt, or a Mac's Control, makes no chord here.
    if m.alt || (m.ctrl && !m.command) {
        return None;
    }
    shared::act(key.name(), Held { command: m.command, shift: m.shift }, focused)
}

/// This frame's presses, carried out. Not while a dialog asks something: the keys are its own then.
pub fn listen(ctx: &egui::Context, view: &mut View, state: &State) {
    if view.dialog.is_some() || egui::Popup::is_any_open(ctx) {
        return;
    }
    let focused = ctx.memory(|m| m.focused().is_some());
    let events = ctx.input(|i| i.events.clone());
    for event in events {
        match event {
            Event::Key { key: Key::Escape, pressed: true, repeat: false, .. } if !focused => {
                if view.side_open {
                    view.side_open = false;
                } else {
                    back(view, state);
                }
            }
            Event::Key { key: Key::ArrowLeft, pressed: true, repeat: false, modifiers, .. } if modifiers.matches_exact(Modifiers::ALT) => back(view, state),
            Event::PointerButton { button: egui::PointerButton::Extra1, pressed: true, .. } => back(view, state),
            Event::Key { key, pressed: true, repeat, modifiers, .. } => match act(key, modifiers, focused) {
                Some(act) if !repeat || repeats(act) => run(view, state, act),
                _ => {}
            },
            Event::Paste(text) if !focused => {
                let text = text.trim();
                if text.starts_with("https://") || text.starts_with("http://") {
                    view.send("openLink", json!({ "text": text, "action": "PLAY" }));
                }
            }
            _ => {}
        }
    }
}

/// Out of an open playlist, or to the page before this one.
fn back(view: &mut View, state: &State) {
    if view.page == Page::Library && state.library.open_local.is_some() {
        view.send("closeLocal", json!({}));
    } else if view.page == Page::Library && (state.library.open.is_some() || state.library.open_loading) {
        view.send("closePlaylist", json!({}));
    } else if let Some(page) = view.before.pop() {
        view.page = page;
        view.went_back = true;
    }
}

fn run(view: &mut View, state: &State, act: Act) {
    match act {
        Act::Send(command) => view.send(command, json!({})),
        Act::Like => {
            if let Some(track) = state.current().cloned() {
                view.with_track("like", &track);
            }
        }
        Act::Seek(by) => {
            let to = (state.position_ms() as i64 + by).clamp(0, state.playback.duration_ms.max(1) as i64);
            view.send("seek", json!({ "positionMs": to }));
        }
        Act::Volume(by) => view.send("volume", json!({ "value": (state.playback.volume + by).clamp(0.0, 1.0) })),
        Act::Boost(by) => {
            let now = f64::from(state.playback.volume_boost_percent.max(100));
            view.send("boostPercent", json!({ "percent": (now + by).clamp(100.0, 1000.0) }));
        }
        Act::Go(page) => view.page = page,
        Act::Search => {
            view.page = Page::Search;
            view.caret_in_search = true;
        }
        Act::Show(panel) => view.toggle_panel(panel),
        // The clipboard's text comes as an event of its own.
        Act::PasteLink => {}
        Act::Help => view.dialog = Some(Dialog::Keys),
    }
}

/// The list of them all.
pub fn sheet(ui: &mut Ui, look: &Look) {
    let mut group = "";
    egui::Grid::new("keys").num_columns(2).spacing(egui::vec2(24.0, 7.0)).show(ui, |ui| {
        for (of, title, chords, _) in KEYS {
            if *of != group {
                group = of;
                ui.label(RichText::new(group).font(look::semibold(13.0)).color(look.accent));
                ui.end_row();
            }
            ui.label(RichText::new(*title).color(look.text));
            let written: Vec<String> = chords.iter().map(|(held, key)| written(ui.ctx(), *held, key)).collect();
            ui.label(RichText::new(written.join("  or  ")).color(look.subtext));
            ui.end_row();
        }
        for (title, chord) in [("Close what is open, or go back", "Esc"), ("Go back", "Alt+Left, or the mouse's back button")] {
            ui.label(RichText::new(title).color(look.text));
            ui.label(RichText::new(chord).color(look.subtext));
            ui.end_row();
        }
    });
}

fn written(ctx: &egui::Context, held: Held, key: &str) -> String {
    if held.shift && !held.command && key == "Slash" {
        return "?".into();
    }
    let Some(key) = Key::from_name(key) else { return key.into() };
    let modifiers = Modifiers { shift: held.shift, command: held.command, ..Modifiers::NONE };
    ctx.format_shortcut(&egui::KeyboardShortcut::new(modifiers, key)).replace("Period", ".").replace("Slash", "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As a keyboard sends it: Ctrl is also `command` away from a Mac.
    fn ctrl() -> Modifiers {
        Modifiers { ctrl: !cfg!(target_os = "macos"), mac_cmd: cfg!(target_os = "macos"), command: true, ..Modifiers::NONE }
    }

    #[test]
    fn every_chord_is_a_key_egui_knows_by_that_name() {
        for (_, title, chords, wanted) in KEYS {
            for (held, name) in *chords {
                let key = Key::from_name(name).expect(name);
                let modifiers = Modifiers { shift: held.shift, ..if held.command { ctrl() } else { Modifiers::NONE } };
                assert_eq!(act(key, modifiers, false), Some(*wanted), "{title}");
                assert_eq!(act(key, Modifiers { alt: true, ..modifiers }, false), None, "{title} with Alt");
            }
        }
        assert_eq!(act(Key::Questionmark, Modifiers::SHIFT, false), Some(Act::Help));
    }
}
