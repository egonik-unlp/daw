//! Song, tracks, notes, automation, parameter registry, undo and the file format.

pub mod automation;
pub mod drums;
pub mod file;
pub mod history;
pub mod macros;
pub mod registry;
pub mod song;
pub mod sound;
pub mod text;
pub mod theory;
pub mod time;

pub use automation::{Lane, LanePoint};
pub use drums::DrumSound;
pub use history::History;
pub use registry::{Curve, PARAM_COUNT, PARAMS, ParamDef, ParamKind, ParamValues, Scope};
pub use sound::{STARTING_SOUNDS, StartingSound, Waveform, apply_sound, load_sound, save_sound};
pub use song::{Chord, ChordQuality, Key, Mode, Note, NoteId, Song, Track, TrackId, TrackKind};
pub use text::{Language, Message};
pub use time::{BarPosition, Tempo, Tick};
