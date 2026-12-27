//! The keyboard, with the chords the desktop app comes with (its `ShortcutAction`). The wire does not say which of
//! them somebody has changed, so here they are always these.

use super::{Page, Panel};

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

/// What is held with a key. `command` is Ctrl, and Command on a Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub command: bool,
    pub shift: bool,
}

const PLAIN: Held = Held { command: false, shift: false };
const SHIFT: Held = Held { command: false, shift: true };
const COMMAND: Held = Held { command: true, shift: false };
const COMMAND_SHIFT: Held = Held { command: true, shift: true };

/// The keys by name: a letter or a figure as itself, `Space`, `Left`, `Period`, `Slash`...
pub type Chords = &'static [(Held, &'static str)];

/// Each shortcut's group, name, chords and what it does.
pub const KEYS: &[(&str, &str, Chords, Act)] = &[
    ("Playing", "Play or pause", &[(PLAIN, "Space"), (PLAIN, "K")], Act::Send("toggle")),
    ("Playing", "Stop", &[(COMMAND, "Period")], Act::Send("stop")),
    ("Playing", "Stop after this song", &[(COMMAND_SHIFT, "Period")], Act::Send("stopAfterCurrent")),
    ("Playing", "Next song", &[(PLAIN, "N"), (COMMAND, "Right")], Act::Send("next")),
    ("Playing", "Previous song", &[(PLAIN, "P"), (COMMAND, "Left")], Act::Send("previous")),
    ("Playing", "Forward 5 seconds", &[(PLAIN, "Right")], Act::Seek(5_000)),
    ("Playing", "Back 5 seconds", &[(PLAIN, "Left")], Act::Seek(-5_000)),
    ("Playing", "Forward 10 seconds", &[(PLAIN, "L")], Act::Seek(10_000)),
    ("Playing", "Back 10 seconds", &[(PLAIN, "J")], Act::Seek(-10_000)),
    ("Playing", "Forward 30 seconds", &[(SHIFT, "Right")], Act::Seek(30_000)),
    ("Playing", "Back 30 seconds", &[(SHIFT, "Left")], Act::Seek(-30_000)),
    ("Playing", "Shuffle", &[(PLAIN, "S")], Act::Send("shuffle")),
    ("Playing", "Repeat", &[(PLAIN, "R")], Act::Send("repeat")),
    ("Playing", "Like the song playing", &[(PLAIN, "F")], Act::Like),
    ("Sound", "Volume up", &[(PLAIN, "Up")], Act::Volume(0.05)),
    ("Sound", "Volume down", &[(PLAIN, "Down")], Act::Volume(-0.05)),
    ("Sound", "Mute", &[(PLAIN, "M")], Act::Send("mute")),
    ("Sound", "Volume booster up", &[(SHIFT, "Up")], Act::Boost(50.0)),
    ("Sound", "Volume booster down", &[(SHIFT, "Down")], Act::Boost(-50.0)),
    ("Going places", "Search, with the caret in the box", &[(COMMAND, "F"), (PLAIN, "Slash")], Act::Search),
    ("Going places", "Home", &[(PLAIN, "1")], Act::Go(Page::Home)),
    ("Going places", "Search", &[(PLAIN, "2")], Act::Go(Page::Search)),
    ("Going places", "Paste link", &[(PLAIN, "3")], Act::Go(Page::Link)),
    ("Going places", "Library", &[(PLAIN, "4")], Act::Go(Page::Library)),
    ("Going places", "Downloads", &[(PLAIN, "5")], Act::Go(Page::Downloads)),
    ("Going places", "Now playing", &[(PLAIN, "6")], Act::Go(Page::NowPlaying)),
    ("Going places", "Queue", &[(PLAIN, "7")], Act::Go(Page::Queue)),
    ("Going places", "Settings", &[(PLAIN, "8")], Act::Go(Page::Settings)),
    ("Going places", "Connect", &[(PLAIN, "9")], Act::Go(Page::Connect)),
    ("Going places", "Play the link you copied", &[(COMMAND, "V")], Act::PasteLink),
    ("Going places", "Show or hide the lyrics", &[(COMMAND, "L")], Act::Show(Panel::Lyrics)),
    ("Going places", "Show or hide the queue beside the page", &[(COMMAND, "U")], Act::Show(Panel::UpNext)),
    ("Going places", "This list", &[(SHIFT, "Slash")], Act::Help),
];

/// What a press means. With something in the keyboard's hands (`focused`: a box being typed in, a button reached with
/// Tab) only the chords with Ctrl in them count, as in the app.
pub fn act(key: &str, held: Held, focused: bool) -> Option<Act> {
    if focused && !held.command {
        return None;
    }
    // A keyboard's own "?" is Shift and "/".
    let key = if key == "Questionmark" { "Slash" } else { key };
    KEYS.iter().find(|k| k.2.contains(&(held, key))).map(|k| k.3)
}

/// Whether holding the key down does it again and again.
pub fn repeats(act: Act) -> bool {
    matches!(act, Act::Seek(_) | Act::Volume(_) | Act::Boost(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_do_what_they_do_in_the_app() {
        assert_eq!(act("Space", PLAIN, false), Some(Act::Send("toggle")));
        assert_eq!(act("Right", PLAIN, false), Some(Act::Seek(5_000)));
        assert_eq!(act("Right", SHIFT, false), Some(Act::Seek(30_000)));
        assert_eq!(act("Right", COMMAND, false), Some(Act::Send("next")));
        assert_eq!(act("F", COMMAND, false), Some(Act::Search));
        assert_eq!(act("1", PLAIN, false), Some(Act::Go(Page::Home)));
        assert_eq!(act("Questionmark", SHIFT, false), Some(Act::Help));
    }

    #[test]
    fn letters_typed_in_a_box_stay_letters() {
        assert_eq!(act("N", PLAIN, true), None);
        assert_eq!(act("Space", PLAIN, true), None);
        assert_eq!(act("L", COMMAND, true), Some(Act::Show(Panel::Lyrics)));
    }

    #[test]
    fn no_chord_means_two_things() {
        let all: Vec<_> = KEYS.iter().flat_map(|k| k.2).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(!all[i + 1..].contains(a), "{a:?} twice");
        }
    }
}
