//! Writing notes from the computer keyboard. Keys are identified by physical position
//! (`event.code`), so `A S D F G H J` stay in place on any layout.

use daw_model::Key;
use daw_model::time::{TICKS_PER_BEAT, Tick};
use serde::{Deserialize, Serialize};

/// In key-locked mode these play the seven notes of the key, from the root upward.
const KEY_LOCKED: [&str; 7] = ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ"];
/// In chromatic mode these are a piano's keys, from C.
const CHROMATIC: [&str; 12] = [
    "KeyA", "KeyW", "KeyS", "KeyE", "KeyD", "KeyF", "KeyT", "KeyG", "KeyY", "KeyH", "KeyU", "KeyJ",
];
const OCTAVE_DOWN: &str = "KeyZ";
const OCTAVE_UP: &str = "KeyX";
const MIN_OCTAVE: i32 = 0;
const MAX_OCTAVE: i32 = 8;
const DEFAULT_OCTAVE: i32 = 4;
/// Previews from the keyboard use keys from here up, to stay clear of the mouse's.
pub const KEYBOARD_PREVIEW_KEYS: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryMode {
    KeyLocked,
    Chromatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Play this note, and write it depending on the transport.
    Note { pitch: u8, preview_key: u32 },
    Octave,
    /// Not a key this mode uses.
    Nothing,
    /// A key already held, repeating. WebKitGTK can report these as fresh presses, so they're
    /// caught here and not left to `event.repeat`.
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldNote {
    pub preview_key: u32,
    pub pitch: u8,
    /// Where it started, if it's being recorded.
    pub started: Option<Tick>,
}

/// Grid and step lengths the keyboard writes with, shared with the mouse's snapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub ticks: Tick,
    pub snap: bool,
}

impl Default for Grid {
    fn default() -> Self {
        Self { ticks: TICKS_PER_BEAT / 4, snap: true }
    }
}

impl Grid {
    /// The nearest grid line, or `tick` itself with snapping off.
    pub fn snap(self, tick: Tick) -> Tick {
        if self.snap {
            (tick + self.ticks / 2) / self.ticks * self.ticks
        } else {
            tick
        }
    }
}

pub struct NoteEntry {
    pub mode: EntryMode,
    pub octave: i32,
    pub cursor: Tick,
    pub grid: Grid,
    /// In the song's terms: which keys are down, and what they're playing.
    held: Vec<(String, HeldNote)>,
}

impl Default for NoteEntry {
    fn default() -> Self {
        Self {
            mode: EntryMode::KeyLocked,
            octave: DEFAULT_OCTAVE,
            cursor: 0,
            grid: Grid::default(),
            held: Vec::new(),
        }
    }
}

impl NoteEntry {
    /// The note a key plays in the current mode and key, if it plays one.
    fn pitch_for(&self, code: &str, key: Key) -> Option<u8> {
        match self.mode {
            EntryMode::KeyLocked => {
                let degree = KEY_LOCKED.iter().position(|k| *k == code)?;
                key.pitch_of_degree(degree, self.octave)
            }
            EntryMode::Chromatic => {
                let offset = CHROMATIC.iter().position(|k| *k == code)? as i32;
                u8::try_from((self.octave + 1) * 12 + offset).ok().filter(|p| *p <= 127)
            }
        }
    }

    pub fn key_down(&mut self, code: &str, key: Key) -> KeyAction {
        if self.held.iter().any(|(held, _)| held == code) {
            return KeyAction::Repeat;
        }
        match code {
            OCTAVE_DOWN => {
                self.octave = (self.octave - 1).max(MIN_OCTAVE);
                return KeyAction::Octave;
            }
            OCTAVE_UP => {
                self.octave = (self.octave + 1).min(MAX_OCTAVE);
                return KeyAction::Octave;
            }
            _ => {}
        }
        let Some(pitch) = self.pitch_for(code, key) else {
            return KeyAction::Nothing;
        };
        let position = CHROMATIC.iter().position(|k| *k == code).unwrap_or(0) as u32;
        let preview_key = KEYBOARD_PREVIEW_KEYS + position;
        let note = HeldNote { preview_key, pitch, started: None };
        self.held.push((code.to_string(), note));
        KeyAction::Note { pitch, preview_key }
    }

    /// Marks a held key's note as being recorded from this position.
    pub fn mark_recorded(&mut self, code: &str, started: Tick) {
        if let Some((_, note)) = self.held.iter_mut().find(|(held, _)| held == code) {
            note.started = Some(started);
        }
    }

    pub fn key_up(&mut self, code: &str) -> Option<HeldNote> {
        let i = self.held.iter().position(|(held, _)| held == code)?;
        Some(self.held.swap_remove(i).1)
    }

    /// Lets go of every key, as losing focus does: their key-ups will never arrive.
    pub fn release_all(&mut self) -> Vec<HeldNote> {
        self.held.drain(..).map(|(_, note)| note).collect()
    }

    /// Each held note being recorded, with its end decided elsewhere.
    pub fn take_recorded(&mut self) -> Vec<HeldNote> {
        self.held.iter_mut().filter(|(_, n)| n.started.is_some()).map(|(_, n)| {
            let note = *n;
            n.started = None;
            note
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use daw_model::Mode;

    use super::*;

    const C_MAJOR: Key = Key { root: 0, mode: Mode::Major };
    const A_MINOR: Key = Key { root: 9, mode: Mode::Minor };
    const D_MAJOR: Key = Key { root: 2, mode: Mode::Major };

    fn pitch(action: KeyAction) -> u8 {
        match action {
            KeyAction::Note { pitch, .. } => pitch,
            other => panic!("expected a note, got {other:?}"),
        }
    }

    fn press(entry: &mut NoteEntry, code: &str, key: Key) -> u8 {
        let p = pitch(entry.key_down(code, key));
        entry.key_up(code);
        p
    }

    #[test]
    fn key_locked_plays_the_notes_of_a_minor() {
        let mut e = NoteEntry::default();
        assert_eq!(press(&mut e, "KeyA", A_MINOR), 69, "A");
        assert_eq!(press(&mut e, "KeyS", A_MINOR), 71, "B");
        assert_eq!(press(&mut e, "KeyD", A_MINOR), 72, "C");
    }

    #[test]
    fn changing_the_key_remaps_the_keys() {
        let mut e = NoteEntry::default();
        assert_eq!(press(&mut e, "KeyA", C_MAJOR), 60);
        assert_eq!(press(&mut e, "KeyA", D_MAJOR), 62, "D");
    }

    #[test]
    fn key_locked_can_only_produce_notes_in_key() {
        let mut e = NoteEntry::default();
        for root in 0..12 {
            for mode in [Mode::Major, Mode::Minor] {
                let key = Key { root, mode };
                for code in KEY_LOCKED {
                    assert!(key.contains(press(&mut e, code, key)), "{} {code}", key.name(daw_model::Language::English));
                }
            }
        }
    }

    #[test]
    fn key_locked_ignores_the_chromatic_keys() {
        let mut e = NoteEntry::default();
        assert_eq!(e.key_down("KeyW", C_MAJOR), KeyAction::Nothing);
    }

    #[test]
    fn chromatic_is_laid_out_like_a_piano() {
        let mut e = NoteEntry { mode: EntryMode::Chromatic, ..NoteEntry::default() };
        let pitches: Vec<u8> = CHROMATIC.iter().map(|c| press(&mut e, c, C_MAJOR)).collect();
        assert_eq!(pitches, (60..72).collect::<Vec<u8>>());
        assert_eq!(press(&mut e, "KeyT", C_MAJOR), 66, "F♯");
    }

    #[test]
    fn octave_keys_shift_and_stop_at_the_ends() {
        let mut e = NoteEntry::default();
        assert_eq!(e.key_down("KeyX", C_MAJOR), KeyAction::Octave);
        assert_eq!(press(&mut e, "KeyA", C_MAJOR), 72);
        e.key_down("KeyZ", C_MAJOR);
        e.key_down("KeyZ", C_MAJOR);
        assert_eq!(press(&mut e, "KeyA", C_MAJOR), 48);
        for _ in 0..20 {
            e.key_down("KeyZ", C_MAJOR);
        }
        assert_eq!(e.octave, MIN_OCTAVE);
        for _ in 0..20 {
            e.key_down("KeyX", C_MAJOR);
        }
        assert_eq!(e.octave, MAX_OCTAVE);
    }

    #[test]
    fn a_held_key_does_not_retrigger() {
        let mut e = NoteEntry::default();
        assert!(matches!(e.key_down("KeyA", C_MAJOR), KeyAction::Note { .. }));
        assert_eq!(e.key_down("KeyA", C_MAJOR), KeyAction::Repeat);
        e.key_up("KeyA");
        assert!(matches!(e.key_down("KeyA", C_MAJOR), KeyAction::Note { .. }));
    }

    /// The note was chosen when the key went down, so the same note has to end.
    #[test]
    fn a_key_up_ends_the_note_it_started_after_an_octave_change() {
        let mut e = NoteEntry::default();
        let down = pitch(e.key_down("KeyA", C_MAJOR));
        e.key_down("KeyX", C_MAJOR);
        assert_eq!(e.key_up("KeyA").unwrap().pitch, down);
    }

    #[test]
    fn a_key_up_for_nothing_held_is_ignored() {
        assert_eq!(NoteEntry::default().key_up("KeyA"), None);
    }

    #[test]
    fn losing_focus_lets_go_of_everything() {
        let mut e = NoteEntry::default();
        e.key_down("KeyA", C_MAJOR);
        e.key_down("KeyS", C_MAJOR);
        assert_eq!(e.release_all().len(), 2);
        assert!(matches!(e.key_down("KeyA", C_MAJOR), KeyAction::Note { .. }));
    }

    #[test]
    fn different_keys_have_different_preview_keys() {
        let mut e = NoteEntry::default();
        let key_of = |a| match a {
            KeyAction::Note { preview_key, .. } => preview_key,
            other => panic!("{other:?}"),
        };
        let a = key_of(e.key_down("KeyA", C_MAJOR));
        let s = key_of(e.key_down("KeyS", C_MAJOR));
        assert_ne!(a, s);
        assert!(a >= KEYBOARD_PREVIEW_KEYS);
    }

    #[test]
    fn the_grid_snaps_to_the_nearest_line_unless_turned_off() {
        let grid = Grid { ticks: 240, snap: true };
        assert_eq!(grid.snap(0), 0);
        assert_eq!(grid.snap(119), 0);
        assert_eq!(grid.snap(120), 240);
        assert_eq!(grid.snap(500), 480);
        assert_eq!(Grid { ticks: 240, snap: false }.snap(500), 500);
    }
}
