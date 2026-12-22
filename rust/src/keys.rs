//! The keyboard, with the chords the desktop app comes with (its `ShortcutAction`). The wire does not say which of
//! them somebody has changed, so here they are always these.

use crate::app::{Page, Panel, View};
use crate::look::{self, Look};
use crate::playlists::Dialog;
use eframe::egui::{self, Event, Key, Modifiers, RichText, Ui};
use noctorium_client::State;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// A command that takes nothing.
    Send(&'static str),
    Like,
    Seek(i64),
    Volume(f32),
    Boost(f64),
    Go(Page),
    Search,
    Show(Panel),
    PasteLink,
    Help,
}

const PLAIN: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const COMMAND: Modifiers = Modifiers::COMMAND;
const COMMAND_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

type Chords = &'static [(Modifiers, Key)];

const KEYS: &[(&str, &str, Chords, Act)] = &[
    ("Playing", "Play or pause", &[(PLAIN, Key::Space), (PLAIN, Key::K)], Act::Send("toggle")),
    ("Playing", "Stop", &[(COMMAND, Key::Period)], Act::Send("stop")),
    ("Playing", "Stop after this song", &[(COMMAND_SHIFT, Key::Period)], Act::Send("stopAfterCurrent")),
    ("Playing", "Next song", &[(PLAIN, Key::N), (COMMAND, Key::ArrowRight)], Act::Send("next")),
    ("Playing", "Previous song", &[(PLAIN, Key::P), (COMMAND, Key::ArrowLeft)], Act::Send("previous")),
    ("Playing", "Forward 5 seconds", &[(PLAIN, Key::ArrowRight)], Act::Seek(5_000)),
    ("Playing", "Back 5 seconds", &[(PLAIN, Key::ArrowLeft)], Act::Seek(-5_000)),
    ("Playing", "Forward 10 seconds", &[(PLAIN, Key::L)], Act::Seek(10_000)),
    ("Playing", "Back 10 seconds", &[(PLAIN, Key::J)], Act::Seek(-10_000)),
    ("Playing", "Forward 30 seconds", &[(SHIFT, Key::ArrowRight)], Act::Seek(30_000)),
    ("Playing", "Back 30 seconds", &[(SHIFT, Key::ArrowLeft)], Act::Seek(-30_000)),
    ("Playing", "Shuffle", &[(PLAIN, Key::S)], Act::Send("shuffle")),
    ("Playing", "Repeat", &[(PLAIN, Key::R)], Act::Send("repeat")),
    ("Playing", "Like the song playing", &[(PLAIN, Key::F)], Act::Like),
    ("Sound", "Volume up", &[(PLAIN, Key::ArrowUp)], Act::Volume(0.05)),
    ("Sound", "Volume down", &[(PLAIN, Key::ArrowDown)], Act::Volume(-0.05)),
    ("Sound", "Mute", &[(PLAIN, Key::M)], Act::Send("mute")),
    ("Sound", "Volume booster up", &[(SHIFT, Key::ArrowUp)], Act::Boost(50.0)),
    ("Sound", "Volume booster down", &[(SHIFT, Key::ArrowDown)], Act::Boost(-50.0)),
    ("Going places", "Search, with the caret in the box", &[(COMMAND, Key::F), (PLAIN, Key::Slash)], Act::Search),
    ("Going places", "Home", &[(PLAIN, Key::Num1)], Act::Go(Page::Home)),
    ("Going places", "Search", &[(PLAIN, Key::Num2)], Act::Go(Page::Search)),
    ("Going places", "Paste link", &[(PLAIN, Key::Num3)], Act::Go(Page::Link)),
    ("Going places", "Library", &[(PLAIN, Key::Num4)], Act::Go(Page::Library)),
    ("Going places", "Downloads", &[(PLAIN, Key::Num5)], Act::Go(Page::Downloads)),
    ("Going places", "Now playing", &[(PLAIN, Key::Num6)], Act::Go(Page::NowPlaying)),
    ("Going places", "Queue", &[(PLAIN, Key::Num7)], Act::Go(Page::Queue)),
    ("Going places", "Settings", &[(PLAIN, Key::Num8)], Act::Go(Page::Settings)),
    ("Going places", "Connect", &[(PLAIN, Key::Num9)], Act::Go(Page::Connect)),
    ("Going places", "Play the link you copied", &[(COMMAND, Key::V)], Act::PasteLink),
    ("Going places", "Show or hide the lyrics", &[(COMMAND, Key::L)], Act::Show(Panel::Lyrics)),
    ("Going places", "Show or hide the queue beside the page", &[(COMMAND, Key::U)], Act::Show(Panel::UpNext)),
    ("Going places", "This list", &[(SHIFT, Key::Slash)], Act::Help),
];

/// What a press means. With something in the keyboard's hands (`focused`: a box being typed in, a button reached with
/// Tab) only the chords with Ctrl in them count, as in the app.
pub fn act(key: Key, modifiers: Modifiers, focused: bool) -> Option<Act> {
    if focused && !modifiers.command {
        return None;
    }
    // A keyboard's own "?" is Shift and "/".
    let key = if key == Key::Questionmark { Key::Slash } else { key };
    KEYS.iter().find(|k| k.2.iter().any(|(m, k)| *k == key && modifiers.matches_exact(*m))).map(|k| k.3)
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
                Some(act) if !repeat || matches!(act, Act::Seek(_) | Act::Volume(_) | Act::Boost(_)) => run(view, state, act),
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
            let written: Vec<String> = chords.iter().map(|(m, k)| written(ui.ctx(), *m, *k)).collect();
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

fn written(ctx: &egui::Context, modifiers: Modifiers, key: Key) -> String {
    if modifiers == SHIFT && key == Key::Slash {
        return "?".into();
    }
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
    fn the_keys_do_what_they_do_in_the_app() {
        assert_eq!(act(Key::Space, PLAIN, false), Some(Act::Send("toggle")));
        assert_eq!(act(Key::ArrowRight, PLAIN, false), Some(Act::Seek(5_000)));
        assert_eq!(act(Key::ArrowRight, SHIFT, false), Some(Act::Seek(30_000)));
        assert_eq!(act(Key::ArrowRight, ctrl(), false), Some(Act::Send("next")));
        assert_eq!(act(Key::F, ctrl(), false), Some(Act::Search));
        assert_eq!(act(Key::Questionmark, SHIFT, false), Some(Act::Help));
    }

    #[test]
    fn letters_typed_in_a_box_stay_letters() {
        assert_eq!(act(Key::N, PLAIN, true), None);
        assert_eq!(act(Key::Space, PLAIN, true), None);
        assert_eq!(act(Key::L, ctrl(), true), Some(Act::Show(Panel::Lyrics)));
    }

    #[test]
    fn no_chord_means_two_things() {
        let all: Vec<_> = KEYS.iter().flat_map(|k| k.2).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(!all[i + 1..].contains(a), "{a:?} twice");
        }
    }
}
