//! Synth voice, drum voices, EQ, compressor and the song renderer. No I/O and no audio driver.
//!
//! The central rule: every processor advances one sample at a time, with no state tied to block
//! boundaries, and control work happens on absolute frames. A buffer can be split anywhere without
//! changing the output, which is what makes playback and export match.

pub mod compile;
pub mod compressor;
pub mod controls;
pub mod denormals;
pub mod drums;
pub mod eq;
mod fade;
pub mod meter;
pub mod metronome;
pub mod pool;
pub mod preview;
pub mod render;
pub mod voice;

pub use compile::{CompiledSong, CompiledTrack, Compiler, compile};
pub use controls::{CONTROL_PERIOD, ParamBlock, SynthControls};
pub use drums::{DrumControls, DrumKit};
pub use meter::{AudioTap, MeterCell, TAP_FRAMES, TrackTaps};
pub use metronome::Metronome;
pub use pool::VoicePool;
pub use preview::PreviewBus;
pub use render::{Renderer, Retired, SongUpdate};
pub use voice::{PARTIALS, Voice};
