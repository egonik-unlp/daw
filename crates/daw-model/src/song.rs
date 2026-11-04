//! The song as the user edits it. Tracks sit behind their own `Arc`s, so an undo step or a compile
//! only copies what changed.

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::automation::Lane;
use crate::registry::{PARAMS, ParamValues};
use crate::time::{Tempo, Tick};

pub const DEFAULT_RATE: u32 = 48_000;
/// Fixed in this change. The field exists so tuning can be added without migrating notes.
pub const DEFAULT_TUNING_A4_HZ: f32 = 440.0;
pub const DEFAULT_STRENGTH: f32 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TrackId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NoteId(pub u64);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: NoteId,
    /// A MIDI number, rendered through the song's `tuning_a4_hz`.
    pub pitch: u8,
    pub start: Tick,
    pub len: Tick,
    /// How hard the note is played, 0 to 1.
    pub strength: f32,
}

impl Note {
    pub fn end(&self) -> Tick {
        self.start + self.len
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackKind {
    Instrument,
    Drums,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub notes: Vec<Note>,
    pub params: ParamValues,
    /// Settings that change over the song. Older projects simply have none.
    #[serde(default)]
    pub automation: Vec<Lane>,
    /// The name of the sound last put on this track.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

impl Track {
    pub fn new(id: TrackId, name: impl Into<String>, kind: TrackKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            notes: Vec::new(),
            params: ParamValues::default(),
            automation: Vec::new(),
            sound: None,
        }
    }

    pub fn lane(&self, setting: &str) -> Option<&Lane> {
        self.automation.iter().find(|l| l.setting == setting)
    }

    pub fn lane_mut(&mut self, setting: &str) -> Option<&mut Lane> {
        self.automation.iter_mut().find(|l| l.setting == setting)
    }

    /// A setting's value at this tick: what its lane says if it has one, or else its fixed value.
    pub fn value_at(&self, index: usize, tick: Tick) -> f32 {
        self.lane(PARAMS[index].id).and_then(|l| l.value_at(tick)).unwrap_or_else(|| self.params.get(index))
    }

    /// Every setting's stored value at this tick: lanes in place of fixed values, before macros.
    pub fn values_at(&self, tick: Tick) -> ParamValues {
        let mut values = self.params.clone();
        for lane in &self.automation {
            if let (Some(index), Some(value)) = (lane.index(), lane.value_at(tick)) {
                values.set(index, value);
            }
        }
        values
    }

    /// What every setting really is at this tick, macros and all.
    pub fn effective_at(&self, tick: Tick) -> ParamValues {
        crate::macros::effective(&self.values_at(tick))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// Pitch class of the root: 0 is C, 11 is B.
    pub root: u8,
    pub mode: Mode,
}

impl Default for Key {
    fn default() -> Self {
        Self { root: 0, mode: Mode::Major }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
}

/// A chord in the optional row. It lasts until the next chord. Chords only inform the hints: they
/// make no sound and never place a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub start: Tick,
    /// Pitch class of the root: 0 is C, 11 is B.
    pub root: u8,
    pub quality: ChordQuality,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub tempo: Tempo,
    pub key: Key,
    /// The rate the song is exported at.
    pub rate: u32,
    pub tuning_a4_hz: f32,
    pub tracks: Vec<Arc<Track>>,
    /// In time order, with one at most on any position.
    #[serde(default)]
    pub chords: Vec<Chord>,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            tempo: Tempo::default(),
            key: Key::default(),
            rate: DEFAULT_RATE,
            tuning_a4_hz: DEFAULT_TUNING_A4_HZ,
            tracks: Vec::new(),
            chords: Vec::new(),
        }
    }
}

impl Song {
    /// The chord in effect at this position, if any has started yet.
    pub fn chord_at(&self, tick: Tick) -> Option<&Chord> {
        let after = self.chords.partition_point(|c| c.start <= tick);
        after.checked_sub(1).map(|i| &self.chords[i])
    }

    /// Puts a chord on the row, in place of any already at that position.
    pub fn set_chord(&mut self, chord: Chord) {
        match self.chords.binary_search_by_key(&chord.start, |c| c.start) {
            Ok(i) => self.chords[i] = chord,
            Err(i) => self.chords.insert(i, chord),
        }
    }

    pub fn remove_chord(&mut self, start: Tick) {
        self.chords.retain(|c| c.start != start);
    }

    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id).map(Arc::as_ref)
    }

    /// Copies the track first if an undo step or a running render still holds it.
    pub fn track_mut(&mut self, id: TrackId) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id).map(Arc::make_mut)
    }

    /// The end of the last note.
    pub fn end_tick(&self) -> Tick {
        let ends = self.tracks.iter().flat_map(|t| t.notes.iter().map(Note::end));
        ends.max().unwrap_or(0)
    }

    pub fn next_note_id(&self) -> u64 {
        let ids = self.tracks.iter().flat_map(|t| t.notes.iter().map(|n| n.id.0));
        ids.max().unwrap_or(0) + 1
    }

    pub fn next_track_id(&self) -> u32 {
        self.tracks.iter().map(|t| t.id.0).max().map_or(1, |id| id + 1)
    }

    /// What a new project opens with, so the first click makes a sound.
    pub fn new_project() -> Self {
        let track = Track::new(TrackId(1), "Melody", TrackKind::Instrument);
        Self { tracks: vec![Arc::new(track)], ..Self::default() }
    }

    /// Why this song can't be a valid project, if it can't.
    pub fn problem(&self) -> Option<String> {
        if !(8_000..=384_000).contains(&self.rate) {
            return Some(format!("its sample rate of {} isn't usable", self.rate));
        }
        if !(self.tuning_a4_hz.is_finite() && self.tuning_a4_hz > 0.0) {
            return Some("its tuning isn't usable".to_string());
        }
        if self.key.root > 11 {
            return Some("its key isn't usable".to_string());
        }
        if self.chords.iter().any(|c| c.root > 11) {
            return Some("it has a chord that isn't usable".to_string());
        }
        if self.chords.windows(2).any(|w| w[0].start >= w[1].start) {
            return Some("its chords are out of order".to_string());
        }
        for (i, t) in self.tracks.iter().enumerate() {
            if self.tracks[..i].iter().any(|other| other.id == t.id) {
                return Some(format!("two tracks share the id {}", t.id.0));
            }
            let mut ids = HashSet::with_capacity(t.notes.len());
            for n in &t.notes {
                if n.pitch > 127 || !(0.0..=1.0).contains(&n.strength) {
                    return Some(format!("track \"{}\" has a note that isn't usable", t.name));
                }
                if !ids.insert(n.id) {
                    return Some(format!("track \"{}\" has two notes with one id", t.name));
                }
            }
            for (i, lane) in t.automation.iter().enumerate() {
                if let Some(problem) = lane.problem() {
                    return Some(problem);
                }
                if t.automation[..i].iter().any(|other| other.setting == lane.setting) {
                    return Some(format!("track \"{}\" has two lanes for one setting", t.name));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::TICKS_PER_BAR;

    fn song() -> Song {
        let mut track = Track::new(TrackId(1), "Melody", TrackKind::Instrument);
        track.notes.push(Note {
            id: NoteId(7),
            pitch: 69,
            start: 3 * TICKS_PER_BAR,
            len: 480,
            strength: 0.123_456_78,
        });
        Song {
            tempo: Tempo::from_bpm(118.97),
            tracks: vec![Arc::new(track)],
            ..Song::default()
        }
    }

    #[test]
    fn a_tempo_change_leaves_every_note_where_it_was() {
        let mut s = song();
        let before = s.tracks[0].notes.clone();
        s.tempo = Tempo::from_bpm(90.0);
        assert_eq!(s.tracks[0].notes, before);
    }

    #[test]
    fn a_song_survives_json_exactly() {
        let s = song();
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Song>(&text).unwrap(), s);
    }

    #[test]
    fn a_new_project_has_one_instrument_ready_to_write_on() {
        let s = Song::new_project();
        assert_eq!(s.tracks.len(), 1);
        assert_eq!(s.tracks[0].kind, TrackKind::Instrument);
        assert!(s.tracks[0].notes.is_empty());
        assert_eq!(s.problem(), None);
    }

    #[test]
    fn it_finds_where_the_song_ends_and_what_ids_are_free() {
        let s = song();
        assert_eq!(s.end_tick(), 3 * TICKS_PER_BAR + 480);
        assert_eq!(s.next_note_id(), 8);
        assert_eq!(s.next_track_id(), 2);
        assert_eq!(Song::default().end_tick(), 0);
    }

    #[test]
    fn editing_a_track_leaves_its_sibling_shared() {
        let mut s = song();
        s.tracks.push(Arc::new(Track::new(TrackId(2), "Other", TrackKind::Instrument)));
        let before = s.clone();
        s.track_mut(TrackId(1)).unwrap().name = "Renamed".to_string();
        assert!(!Arc::ptr_eq(&before.tracks[0], &s.tracks[0]));
        assert!(Arc::ptr_eq(&before.tracks[1], &s.tracks[1]));
        assert_eq!(before.tracks[0].name, "Melody");
    }

    #[test]
    fn it_notices_problems() {
        let mut s = song();
        assert_eq!(s.problem(), None);
        s.rate = 0;
        assert!(s.problem().is_some());
        let mut s = song();
        s.track_mut(TrackId(1)).unwrap().notes[0].pitch = 200;
        assert!(s.problem().is_some());
        let mut s = song();
        let t = s.track_mut(TrackId(1)).unwrap();
        let copy = t.notes[0].clone();
        t.notes.push(copy);
        assert!(s.problem().is_some());
    }

    #[test]
    fn chords_stay_in_order_and_last_until_the_next() {
        let chord = |start, root| Chord { start, root, quality: ChordQuality::Major };
        let mut s = Song::default();
        assert_eq!(s.chord_at(0), None);
        s.set_chord(chord(3840, 7));
        s.set_chord(chord(0, 0));
        assert_eq!(s.problem(), None);
        assert_eq!(s.chord_at(0).map(|c| c.root), Some(0));
        assert_eq!(s.chord_at(3839).map(|c| c.root), Some(0));
        assert_eq!(s.chord_at(3840).map(|c| c.root), Some(7));
        assert_eq!(s.chord_at(999_999).map(|c| c.root), Some(7));
        s.set_chord(chord(0, 5));
        assert_eq!(s.chords.len(), 2, "replaced, not added");
        assert_eq!(s.chord_at(0).map(|c| c.root), Some(5));
        s.remove_chord(0);
        assert_eq!(s.chord_at(0), None);
    }

    #[test]
    fn chords_survive_json_and_older_files_have_none() {
        let mut s = song();
        s.set_chord(Chord { start: 960, root: 9, quality: ChordQuality::Minor });
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Song>(&text).unwrap(), s);

        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value.as_object_mut().unwrap().remove("chords");
        let older: Song = serde_json::from_value(value).unwrap();
        assert!(older.chords.is_empty());
    }

    #[test]
    fn a_new_song_is_c_major_at_120_and_440() {
        let s = Song::default();
        assert_eq!((s.key.root, s.key.mode), (0, Mode::Major));
        assert_eq!(s.tempo.bpm(), 120.0);
        assert_eq!((s.tuning_a4_hz, s.rate), (440.0, 48_000));
    }
}
