//! What the interface reads back. Everything is in plain values, and a song view only carries the
//! tracks that changed since the interface last asked.

use daw_model::registry::{Curve, ParamDef};
use daw_model::macros;
use daw_model::sound::shown_sound_name;
use daw_model::theory::pitch_class;
use daw_model::{
    Chord, ChordQuality, DrumSound, Key, Lane, LanePoint, Language, Mode, Note, Scope, Song, StartingSound, Track, TrackKind,
};
use serde::Serialize;

use crate::entry::EntryMode;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NoteView {
    pub id: u64,
    pub pitch: u8,
    pub start: u64,
    pub len: u64,
    pub strength: f32,
}

impl From<&Note> for NoteView {
    fn from(n: &Note) -> Self {
        Self { id: n.id.0, pitch: n.pitch, start: n.start, len: n.len, strength: n.strength }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrackView {
    pub id: u32,
    pub name: String,
    pub kind: TrackKind,
    pub notes: Vec<NoteView>,
    /// What each setting really is, macros and all, in the order of [`ParamDefView`]s.
    pub params: Vec<f32>,
    pub automation: Vec<LaneView>,
    /// The sound last put on this track, as the project stores it: a starting sound's id, or the
    /// name a sound file gave it.
    pub sound: Option<String>,
    /// That sound's name as it is shown, in the current language for a starting sound.
    pub sound_name: Option<String>,
}

/// One setting's lane.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaneView {
    pub setting: String,
    /// The setting's position in the settings list.
    pub index: usize,
    pub points: Vec<LanePoint>,
}

impl From<&Lane> for LaneView {
    fn from(l: &Lane) -> Self {
        Self { setting: l.setting.clone(), index: l.index().unwrap_or(usize::MAX), points: l.points.clone() }
    }
}

/// A sound that can be chosen for a track.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StartingSoundView {
    /// What a track stores and what choosing it sends: its English name, whatever the language.
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

impl StartingSoundView {
    pub fn new(sound: &StartingSound, language: Language) -> Self {
        Self { id: sound.name, name: sound.name(language), description: sound.description(language) }
    }
}

/// Settings that aren't at their fixed value at the current position because of a lane, for controls
/// to move with. That includes whatever an automated macro is pushing.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AutomatedView {
    pub track: u32,
    /// (position in the settings list, value).
    pub values: Vec<(usize, f32)>,
}

impl TrackView {
    pub fn new(t: &Track, language: Language) -> Self {
        Self {
            id: t.id.0,
            name: t.name.clone(),
            kind: t.kind,
            notes: t.notes.iter().map(NoteView::from).collect(),
            params: macros::effective(&t.params).0.to_vec(),
            automation: t.automation.iter().map(LaneView::from).collect(),
            sound: t.sound.clone(),
            sound_name: t.sound.as_deref().map(|stored| shown_sound_name(stored, language)),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyView {
    pub root: u8,
    pub mode: Mode,
    pub name: String,
    /// For each pitch class, whether it's in the key. Rows are marked from this.
    pub in_key: [bool; 12],
    /// The name of every note, spelled the way this key would.
    pub pitch_names: Vec<String>,
    /// The seven chords built on the notes of this key.
    pub chords: Vec<ChordChoiceView>,
}

/// A chord that could be placed.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChordChoiceView {
    pub root: u8,
    pub quality: ChordQuality,
    pub name: String,
}

/// A chord on the row.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChordView {
    pub start: u64,
    pub root: u8,
    pub quality: ChordQuality,
    pub name: String,
    /// For each pitch class, whether it's in the chord, and so stable over it.
    pub tones: [bool; 12],
}

impl ChordView {
    pub fn new(chord: &Chord, key: Key, language: Language) -> Self {
        Self {
            start: chord.start,
            root: chord.root,
            quality: chord.quality,
            name: key.chord_name(chord.root, chord.quality, language),
            tones: std::array::from_fn(|pc| chord.contains(pc as u8)),
        }
    }
}

impl KeyView {
    pub fn new(key: Key, language: Language) -> Self {
        let mut in_key = [false; 12];
        for pitch in 0..12 {
            in_key[pitch_class(pitch) as usize] = key.contains(pitch);
        }
        Self {
            root: key.root,
            mode: key.mode,
            name: key.name(language),
            in_key,
            pitch_names: (0..=127).map(|p| key.pitch_name(p, language)).collect(),
            chords: key
                .chords()
                .into_iter()
                .map(|(root, quality)| ChordChoiceView { root, quality, name: key.chord_name(root, quality, language) })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SongView {
    pub bpm: f64,
    pub key: KeyView,
    pub rate: u32,
    pub end_tick: u64,
    /// Every track's id, in order.
    pub track_order: Vec<u32>,
    /// Only the tracks that changed.
    pub changed_tracks: Vec<TrackView>,
    pub chords: Vec<ChordView>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// A save that failed, until one succeeds.
    pub save_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioView {
    /// Why there's no audio, and what to do about it. `None` when audio is working.
    pub off_message: Option<String>,
    pub buffer: u32,
    pub rate: u32,
    pub latency_ms: f64,
    pub dropouts: u32,
    /// The project's rate if the audio server runs at a different one.
    pub project_rate_differs: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TransportView {
    pub playing: bool,
    pub recording: bool,
    pub metronome: bool,
    pub tick: u64,
    pub bar: u64,
    pub beat: u64,
    /// What pressing Play will do, in a sentence.
    pub plays: String,
    pub audio: AudioView,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    pub mode: EntryMode,
    pub octave: i32,
    pub cursor: u64,
    pub grid_ticks: u64,
    pub snap: bool,
    pub previews: bool,
}

/// A setting, as a control needs to show it. Every control reads its range and wording from here.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParamDefView {
    pub id: &'static str,
    pub label: &'static str,
    pub term: &'static str,
    pub description: &'static str,
    /// A code the interface words, for example `cents` or `Hz`.
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub exponential: bool,
    /// The names of a stepped setting's values. Empty for one that moves smoothly.
    pub options: &'static [&'static str],
    pub scope: Scope,
    pub level: u8,
}

impl ParamDefView {
    pub fn new(p: &ParamDef, language: Language) -> Self {
        let text = p.text(language);
        Self {
            id: p.id,
            label: text.label,
            term: text.term,
            description: text.description,
            unit: p.unit,
            min: p.min,
            max: p.max,
            default: p.default,
            exponential: p.curve == Curve::Exponential,
            options: p.options(language),
            scope: p.scope,
            level: p.level,
        }
    }
}

/// A drum sound and which settings belong to it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DrumSoundView {
    pub pitch: u8,
    pub name: &'static str,
    /// Positions in the settings list: pitch, length, tone, level.
    pub params: [usize; 4],
}

impl DrumSoundView {
    pub fn new(s: DrumSound, language: Language) -> Self {
        let first = s.first_param();
        Self { pitch: s.pitch(), name: s.name(language), params: [first, first + 1, first + 2, first + 3] }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrackMeterView {
    pub id: u32,
    pub peak: f32,
}

/// Peaks since the last time the interface asked, as linear levels where 1 is full scale.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MeterView {
    pub tracks: Vec<TrackMeterView>,
    pub song: f32,
    /// The song has gone over full scale since playing last began.
    pub over: bool,
}

/// What the mix panel reads while it's open.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MixView {
    /// The most the compressor has turned the track down since the last read, in dB.
    pub reduction_db: f32,
    /// The track's sound after its EQ, one level in dB per band, evenly across the picture from low
    /// to high. Empty when there's no audio to look at.
    pub spectrum: Vec<f32>,
}

/// For the track list and anything else that needs a song's shape without its notes.
pub fn track_order(song: &Song) -> Vec<u32> {
    song.tracks.iter().map(|t| t.id.0).collect()
}
