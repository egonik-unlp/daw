//! Every setting is declared once here. That one declaration serves automation, UI controls, undo,
//! the file format and the sound-match search, so "any setting can be automated" holds by
//! construction. An id is stable once shipped, because project files refer to settings by id.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Linear,
    /// Equal movement of a control gives equal ratios. For times and frequencies. Needs `min > 0`.
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    /// Changes smoothly.
    Continuous,
    /// Whole values from `min` to `max`, named by `options`. Changes at the exact point written.
    Stepped { options: &'static [&'static str] },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Scope {
    Synth,
    Drum,
    Mix,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamDef {
    /// Stable id, used in files and in automation lanes.
    pub id: &'static str,
    /// Plain-language name.
    pub label: &'static str,
    /// The standard production term, shown alongside the label so it can be learned.
    pub term: &'static str,
    pub description: &'static str,
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub curve: Curve,
    pub kind: ParamKind,
    pub scope: Scope,
    /// The sound panel level that first shows this setting, from 0, the macros, to 3.
    pub level: u8,
}

impl ParamDef {
    /// `value` as a control position from 0 to 1.
    pub fn normalize(&self, value: f32) -> f32 {
        let v = value.clamp(self.min, self.max);
        match self.curve {
            Curve::Linear => (v - self.min) / (self.max - self.min),
            Curve::Exponential => (v / self.min).ln() / (self.max / self.min).ln(),
        }
    }

    /// The value at a control position from 0 to 1. Stepped settings land on whole values.
    pub fn denormalize(&self, position: f32) -> f32 {
        let x = position.clamp(0.0, 1.0);
        let v = match self.curve {
            Curve::Linear => self.min + x * (self.max - self.min),
            Curve::Exponential => self.min * (self.max / self.min).powf(x),
        };
        match self.kind {
            ParamKind::Continuous => v.clamp(self.min, self.max),
            ParamKind::Stepped { .. } => v.round().clamp(self.min, self.max),
        }
    }
}

const HARMONIC: &str = "How strong this harmonic is. Harmonics are the higher tones inside a note that give it its character.";
const LFO_SHAPES: &[&str] = &["Smooth", "Triangle", "Square"];
const UNISON_COUNTS: &[&str] = &["1", "2", "3"];
const OFF_ON: &[&str] = &["Off", "On"];

macro_rules! registry {
    ($(
        $name:ident: $id:literal, $label:literal, $term:literal, $description:expr, $unit:literal,
        $min:literal ..= $max:literal, default $default:expr, $curve:ident, $kind:expr, $scope:ident, $level:literal;
    )*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy)]
        enum Position { $($name,)* Count }

        /// Dense indices into a track's parameter block, for code that names a setting.
        pub mod index {
            use super::Position;
            $(pub const $name: usize = Position::$name as usize;)*
        }

        pub const PARAM_COUNT: usize = Position::Count as usize;

        pub static PARAMS: [ParamDef; PARAM_COUNT] = [$(ParamDef {
            id: $id,
            label: $label,
            term: $term,
            description: $description,
            unit: $unit,
            min: $min,
            max: $max,
            default: $default,
            curve: Curve::$curve,
            kind: $kind,
            scope: Scope::$scope,
            level: $level,
        },)*];
    };
}

const C: ParamKind = ParamKind::Continuous;

registry! {
    MACRO_BRIGHT: "synth/macro.bright", "Bright", "Tone macro", "How clear or dull the sound is. Up lets more of its top through.", "±", -1.0 ..= 1.0, default 0.0, Linear, C, Synth, 0;
    MACRO_BODY: "synth/macro.body", "Body", "Low harmonics macro", "How full and solid each note feels, or how thin.", "±", -1.0 ..= 1.0, default 0.0, Linear, C, Synth, 0;
    MACRO_PUNCH: "synth/macro.punch", "Punch", "Envelope macro", "How sharply each note starts and falls back. Up hits harder, down swells more softly.", "±", -1.0 ..= 1.0, default 0.0, Linear, C, Synth, 0;
    MACRO_MOTION: "synth/macro.motion", "Motion", "Modulation macro", "How much the sound moves and widens while a note holds.", "±", -1.0 ..= 1.0, default 0.0, Linear, C, Synth, 0;

    H01: "synth/harmonic.01", "Harmonic 1", "Fundamental", "How strong the note's main tone is.", "", 0.0 ..= 1.0, default 1.0, Linear, C, Synth, 1;
    H02: "synth/harmonic.02", "Harmonic 2", "Harmonic 2", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 2.0, Linear, C, Synth, 1;
    H03: "synth/harmonic.03", "Harmonic 3", "Harmonic 3", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 3.0, Linear, C, Synth, 1;
    H04: "synth/harmonic.04", "Harmonic 4", "Harmonic 4", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 4.0, Linear, C, Synth, 1;
    H05: "synth/harmonic.05", "Harmonic 5", "Harmonic 5", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 5.0, Linear, C, Synth, 1;
    H06: "synth/harmonic.06", "Harmonic 6", "Harmonic 6", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 6.0, Linear, C, Synth, 1;
    H07: "synth/harmonic.07", "Harmonic 7", "Harmonic 7", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 7.0, Linear, C, Synth, 1;
    H08: "synth/harmonic.08", "Harmonic 8", "Harmonic 8", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 8.0, Linear, C, Synth, 1;
    H09: "synth/harmonic.09", "Harmonic 9", "Harmonic 9", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 9.0, Linear, C, Synth, 1;
    H10: "synth/harmonic.10", "Harmonic 10", "Harmonic 10", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 10.0, Linear, C, Synth, 1;
    H11: "synth/harmonic.11", "Harmonic 11", "Harmonic 11", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 11.0, Linear, C, Synth, 1;
    H12: "synth/harmonic.12", "Harmonic 12", "Harmonic 12", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 12.0, Linear, C, Synth, 1;
    H13: "synth/harmonic.13", "Harmonic 13", "Harmonic 13", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 13.0, Linear, C, Synth, 1;
    H14: "synth/harmonic.14", "Harmonic 14", "Harmonic 14", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 14.0, Linear, C, Synth, 1;
    H15: "synth/harmonic.15", "Harmonic 15", "Harmonic 15", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 15.0, Linear, C, Synth, 1;
    H16: "synth/harmonic.16", "Harmonic 16", "Harmonic 16", HARMONIC, "", 0.0 ..= 1.0, default 1.0 / 16.0, Linear, C, Synth, 1;
    HARMONIC_TILT: "synth/harmonic.tilt", "Upper harmonics fall-off", "Spectral tilt", "How quickly the harmonics above the 16th fade away. Further down sounds softer.", "dB/oct", -24.0 ..= 0.0, default -6.0, Linear, C, Synth, 2;

    NOISE_LEVEL: "synth/noise.level", "Breath", "Noise level", "Adds a soft hiss to the note, like breath or air.", "", 0.0 ..= 1.0, default 0.0, Linear, C, Synth, 2;
    PITCH_FINE: "synth/pitch.fine", "Fine pitch", "Fine tune", "Nudges the whole sound slightly higher or lower.", "cents", -100.0 ..= 100.0, default 0.0, Linear, C, Synth, 3;
    SYNTH_LEVEL: "synth/level", "Sound level", "Patch gain", "How loud this sound is before it reaches the track's level.", "", 0.0 ..= 1.0, default 0.25, Linear, C, Synth, 3;

    FILTER_CUTOFF: "synth/filter.cutoff", "Clearness", "Filter cutoff", "How much of the upper part of the sound gets through. Lower sounds duller.", "Hz", 20.0 ..= 20000.0, default 20000.0, Exponential, C, Synth, 2;
    FILTER_RESONANCE: "synth/filter.resonance", "Ring", "Filter resonance", "Adds a ringing emphasis at the point where the sound starts to dull.", "", 0.0 ..= 1.0, default 0.0, Linear, C, Synth, 2;
    FILTER_ENV_AMOUNT: "synth/filter.env_amount", "Brightness change", "Filter envelope amount", "How far the brightness moves during a note.", "oct", -6.0 ..= 6.0, default 0.0, Linear, C, Synth, 1;
    FILTER_ATTACK: "synth/filter_env.attack", "Brightness rise", "Filter attack", "How long the brightness takes to rise at the start of a note.", "s", 0.001 ..= 5.0, default 0.005, Exponential, C, Synth, 1;
    FILTER_DECAY: "synth/filter_env.decay", "Brightness settle", "Filter decay", "How long the brightness takes to fall back after that rise.", "s", 0.001 ..= 10.0, default 0.3, Exponential, C, Synth, 1;
    FILTER_SUSTAIN: "synth/filter_env.sustain", "Brightness hold", "Filter sustain", "How much of the brightness change stays while a note is held.", "", 0.0 ..= 1.0, default 0.5, Linear, C, Synth, 1;
    FILTER_RELEASE: "synth/filter_env.release", "Brightness fade", "Filter release", "How long the brightness change takes to fade after a note ends.", "s", 0.001 ..= 10.0, default 0.2, Exponential, C, Synth, 1;

    AMP_ATTACK: "synth/amp.attack", "Fade in", "Attack", "How long a note takes to reach full loudness when it starts.", "s", 0.001 ..= 5.0, default 0.005, Exponential, C, Synth, 1;
    AMP_DECAY: "synth/amp.decay", "Settle", "Decay", "How long a note takes to fall from its first peak to its held loudness.", "s", 0.001 ..= 10.0, default 0.2, Exponential, C, Synth, 1;
    AMP_SUSTAIN: "synth/amp.sustain", "Hold", "Sustain", "How loud a note stays while it is held.", "", 0.0 ..= 1.0, default 0.8, Linear, C, Synth, 1;
    AMP_RELEASE: "synth/amp.release", "Fade out", "Release", "How long a note takes to fade after it ends.", "s", 0.001 ..= 10.0, default 0.15, Exponential, C, Synth, 1;

    LFO_RATE: "synth/lfo.rate", "Wobble speed", "LFO rate", "How fast the wobble moves.", "Hz", 0.05 ..= 30.0, default 5.0, Exponential, C, Synth, 2;
    LFO_SHAPE: "synth/lfo.shape", "Wobble shape", "LFO shape", "Whether the wobble glides or jumps.", "", 0.0 ..= 2.0, default 0.0, Linear, ParamKind::Stepped { options: LFO_SHAPES }, Synth, 2;
    LFO_PITCH: "synth/lfo.pitch", "Pitch wobble", "Vibrato depth", "How far the wobble bends the pitch.", "cents", 0.0 ..= 200.0, default 0.0, Linear, C, Synth, 2;
    LFO_FILTER: "synth/lfo.filter", "Brightness wobble", "LFO to filter", "How far the wobble moves the brightness.", "oct", 0.0 ..= 4.0, default 0.0, Linear, C, Synth, 2;
    LFO_AMP: "synth/lfo.amp", "Loudness wobble", "Tremolo depth", "How far the wobble moves the loudness.", "", 0.0 ..= 1.0, default 0.0, Linear, C, Synth, 2;

    UNISON_COUNT: "synth/unison.count", "Layers", "Unison voices", "How many copies of each note play together. New notes use the new number. Each copy counts towards the track's limit of notes.", "", 0.0 ..= 2.0, default 0.0, Linear, ParamKind::Stepped { options: UNISON_COUNTS }, Synth, 2;
    UNISON_DETUNE: "synth/unison.detune", "Layer spread in pitch", "Unison detune", "How far apart in pitch the copies are. More sounds thicker.", "cents", 0.0 ..= 50.0, default 8.0, Linear, C, Synth, 2;
    UNISON_SPREAD: "synth/unison.spread", "Layer width", "Unison stereo spread", "How far the copies spread to the left and right.", "", 0.0 ..= 1.0, default 0.5, Linear, C, Synth, 2;

    TRACK_LEVEL: "mix/level", "Level", "Track fader", "How loud this track is in the song.", "dB", -60.0 ..= 12.0, default 0.0, Linear, C, Mix, 1;
    TRACK_MUTE: "mix/mute", "Mute", "Mute", "Silences this track. Soloing it brings it back.", "", 0.0 ..= 1.0, default 0.0, Linear, ParamKind::Stepped { options: OFF_ON }, Mix, 1;
    TRACK_SOLO: "mix/solo", "Solo", "Solo", "Plays only the tracks that have this on, even if they are muted.", "", 0.0 ..= 1.0, default 0.0, Linear, ParamKind::Stepped { options: OFF_ON }, Mix, 1;

    EQ_BYPASS: "mix/eq.bypass", "Skip the tone shaping", "EQ bypass", "Hears the track without any of these tone changes. Your settings are kept.", "", 0.0 ..= 1.0, default 0.0, Linear, ParamKind::Stepped { options: OFF_ON }, Mix, 1;
    EQ_LOW_CUT: "mix/eq.low_cut", "Remove lows below", "Low cut", "Removes everything lower than this. All the way down, nothing is removed.", "Hz", 20.0 ..= 1000.0, default 20.0, Exponential, C, Mix, 1;
    EQ_LOW_SHELF_FREQ: "mix/eq.low_shelf.freq", "Lows up to", "Low shelf frequency", "Where the lows control stops having an effect.", "Hz", 40.0 ..= 800.0, default 120.0, Exponential, C, Mix, 1;
    EQ_LOW_SHELF_GAIN: "mix/eq.low_shelf.gain", "Lows", "Low shelf gain", "Makes everything lower than its point louder or quieter. Up adds weight, down thins it out.", "dB", -18.0 ..= 18.0, default 0.0, Linear, C, Mix, 1;
    EQ_PEAK1_FREQ: "mix/eq.peak1.freq", "First band at", "Peak 1 frequency", "Which part of the sound the first band changes.", "Hz", 60.0 ..= 4000.0, default 400.0, Exponential, C, Mix, 1;
    EQ_PEAK1_GAIN: "mix/eq.peak1.gain", "First band", "Peak 1 gain", "Makes one part of the sound louder or quieter.", "dB", -18.0 ..= 18.0, default 0.0, Linear, C, Mix, 1;
    EQ_PEAK1_WIDTH: "mix/eq.peak1.width", "First band narrowness", "Peak 1 Q", "How narrow the first band is. Higher changes less of the sound around its point.", "Q", 0.3 ..= 8.0, default 1.0, Exponential, C, Mix, 1;
    EQ_PEAK2_FREQ: "mix/eq.peak2.freq", "Second band at", "Peak 2 frequency", "Which part of the sound the second band changes.", "Hz", 400.0 ..= 16000.0, default 2500.0, Exponential, C, Mix, 1;
    EQ_PEAK2_GAIN: "mix/eq.peak2.gain", "Second band", "Peak 2 gain", "Makes another part of the sound louder or quieter.", "dB", -18.0 ..= 18.0, default 0.0, Linear, C, Mix, 1;
    EQ_PEAK2_WIDTH: "mix/eq.peak2.width", "Second band narrowness", "Peak 2 Q", "How narrow the second band is. Higher changes less of the sound around its point.", "Q", 0.3 ..= 8.0, default 1.0, Exponential, C, Mix, 1;
    EQ_HIGH_SHELF_FREQ: "mix/eq.high_shelf.freq", "Highs from", "High shelf frequency", "Where the highs control starts having an effect.", "Hz", 1000.0 ..= 18000.0, default 8000.0, Exponential, C, Mix, 1;
    EQ_HIGH_SHELF_GAIN: "mix/eq.high_shelf.gain", "Highs", "High shelf gain", "Makes everything higher than its point louder or quieter. Up adds sparkle, down softens.", "dB", -18.0 ..= 18.0, default 0.0, Linear, C, Mix, 1;

    COMP_BYPASS: "mix/comp.bypass", "Skip evening out", "Compressor bypass", "Hears the track without evening out its loudness. Your settings are kept.", "", 0.0 ..= 1.0, default 1.0, Linear, ParamKind::Stepped { options: OFF_ON }, Mix, 1;
    COMP_THRESHOLD: "mix/comp.threshold", "Turn down above", "Threshold", "Anything louder than this gets turned down. Lower affects more of the track.", "dB", -60.0 ..= 0.0, default -18.0, Linear, C, Mix, 1;
    COMP_RATIO: "mix/comp.ratio", "How firmly", "Ratio", "How hard loud moments are turned down. At 1 nothing changes; at 20 they barely get past the line.", ":1", 1.0 ..= 20.0, default 3.0, Exponential, C, Mix, 1;
    COMP_ATTACK: "mix/comp.attack", "Reacts in", "Attack", "How fast it turns down once a sound gets loud. Slower lets the start of each note through.", "s", 0.0001 ..= 0.2, default 0.01, Exponential, C, Mix, 1;
    COMP_RELEASE: "mix/comp.release", "Recovers in", "Release", "How fast it lets go once the sound gets quieter.", "s", 0.01 ..= 2.0, default 0.15, Exponential, C, Mix, 1;
    COMP_MAKEUP: "mix/comp.makeup", "Add back", "Makeup gain", "Turns the whole track up afterwards, to make up for what was turned down.", "dB", 0.0 ..= 24.0, default 0.0, Linear, C, Mix, 1;

    KICK_PITCH: "drum/kick.pitch", "Kick pitch", "Tune", "How low or high the kick sounds.", "Hz", 30.0 ..= 120.0, default 50.0, Exponential, C, Drum, 1;
    KICK_LENGTH: "drum/kick.length", "Kick length", "Decay", "How long each kick rings.", "s", 0.05 ..= 2.0, default 0.35, Exponential, C, Drum, 1;
    KICK_TONE: "drum/kick.tone", "Kick punch", "Click and sweep", "How hard the start of each kick hits. More sounds tighter and clearer.", "", 0.0 ..= 1.0, default 0.5, Linear, C, Drum, 1;
    KICK_LEVEL: "drum/kick.level", "Kick level", "Level", "How loud the kick is within this track.", "", 0.0 ..= 1.0, default 0.9, Linear, C, Drum, 1;

    SNARE_PITCH: "drum/snare.pitch", "Snare pitch", "Tune", "How low or high the body of the snare sounds.", "Hz", 100.0 ..= 400.0, default 185.0, Exponential, C, Drum, 1;
    SNARE_LENGTH: "drum/snare.length", "Snare length", "Decay", "How long each snare rings.", "s", 0.05 ..= 1.0, default 0.2, Exponential, C, Drum, 1;
    SNARE_TONE: "drum/snare.tone", "Snare snap", "Noise tone", "How bright and rattly the snare is compared with its body.", "", 0.0 ..= 1.0, default 0.5, Linear, C, Drum, 1;
    SNARE_LEVEL: "drum/snare.level", "Snare level", "Level", "How loud the snare is within this track.", "", 0.0 ..= 1.0, default 0.7, Linear, C, Drum, 1;

    CLOSED_HAT_PITCH: "drum/closed_hat.pitch", "Closed hi-hat pitch", "Tune", "How low or high the closed hi-hat sounds.", "Hz", 150.0 ..= 600.0, default 300.0, Exponential, C, Drum, 1;
    CLOSED_HAT_LENGTH: "drum/closed_hat.length", "Closed hi-hat length", "Decay", "How long each closed hi-hat rings.", "s", 0.01 ..= 0.3, default 0.05, Exponential, C, Drum, 1;
    CLOSED_HAT_TONE: "drum/closed_hat.tone", "Closed hi-hat brightness", "High-pass", "How thin and bright the closed hi-hat is.", "", 0.0 ..= 1.0, default 0.5, Linear, C, Drum, 1;
    CLOSED_HAT_LEVEL: "drum/closed_hat.level", "Closed hi-hat level", "Level", "How loud the closed hi-hat is within this track.", "", 0.0 ..= 1.0, default 0.4, Linear, C, Drum, 1;

    OPEN_HAT_PITCH: "drum/open_hat.pitch", "Open hi-hat pitch", "Tune", "How low or high the open hi-hat sounds.", "Hz", 150.0 ..= 600.0, default 300.0, Exponential, C, Drum, 1;
    OPEN_HAT_LENGTH: "drum/open_hat.length", "Open hi-hat length", "Decay", "How long each open hi-hat rings. A closed hi-hat cuts it short.", "s", 0.05 ..= 2.0, default 0.4, Exponential, C, Drum, 1;
    OPEN_HAT_TONE: "drum/open_hat.tone", "Open hi-hat brightness", "High-pass", "How thin and bright the open hi-hat is.", "", 0.0 ..= 1.0, default 0.5, Linear, C, Drum, 1;
    OPEN_HAT_LEVEL: "drum/open_hat.level", "Open hi-hat level", "Level", "How loud the open hi-hat is within this track.", "", 0.0 ..= 1.0, default 0.4, Linear, C, Drum, 1;
}

/// The position in [`PARAMS`] of the setting with this id.
pub fn index_of(id: &str) -> Option<usize> {
    PARAMS.iter().position(|p| p.id == id)
}

/// One value per registered setting, in registry order. Saved by id, so settings can be added
/// without breaking older files, and a setting missing from a file takes its default.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamValues(pub Box<[f32; PARAM_COUNT]>);

impl Default for ParamValues {
    fn default() -> Self {
        let mut values = [0.0; PARAM_COUNT];
        for (v, p) in values.iter_mut().zip(PARAMS.iter()) {
            *v = p.default;
        }
        Self(Box::new(values))
    }
}

impl ParamValues {
    pub fn get(&self, index: usize) -> f32 {
        self.0[index]
    }

    pub fn set(&mut self, index: usize, value: f32) {
        self.0[index] = value.clamp(PARAMS[index].min, PARAMS[index].max);
    }
}

impl Serialize for ParamValues {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let map: BTreeMap<&str, f32> = PARAMS.iter().map(|p| p.id).zip(self.0.iter().copied()).collect();
        map.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ParamValues {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, f32>::deserialize(deserializer)?;
        let mut values = Self::default();
        for (id, value) in map {
            let index = index_of(&id)
                .ok_or_else(|| serde::de::Error::custom(format!("unknown setting {id}")))?;
            values.set(index, value);
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn ids_are_unique_and_scoped() {
        let mut seen = HashSet::new();
        for p in &PARAMS {
            assert!(seen.insert(p.id), "duplicate id {}", p.id);
            let prefix = match p.scope {
                Scope::Synth => "synth/",
                Scope::Drum => "drum/",
                Scope::Mix => "mix/",
            };
            assert!(p.id.starts_with(prefix), "{} is in the wrong scope", p.id);
        }
    }

    #[test]
    fn every_setting_is_described_for_someone_new() {
        for p in &PARAMS {
            assert!(!p.label.is_empty(), "{}", p.id);
            assert!(!p.term.is_empty(), "{}", p.id);
            assert!(p.description.len() > 10, "{}", p.id);
            assert!(p.description.ends_with('.'), "{}", p.id);
        }
    }

    #[test]
    fn ranges_and_defaults_are_valid() {
        for p in &PARAMS {
            assert!(p.min < p.max, "{}", p.id);
            assert!((p.min..=p.max).contains(&p.default), "{}", p.id);
            if p.curve == Curve::Exponential {
                assert!(p.min > 0.0, "{}", p.id);
            }
            if let ParamKind::Stepped { options } = p.kind {
                assert_eq!(options.len() as f32, p.max - p.min + 1.0, "{}", p.id);
                assert_eq!(p.default.fract(), 0.0, "{}", p.id);
            }
        }
    }

    #[test]
    fn positions_and_values_round_trip() {
        for p in &PARAMS {
            for i in 0..=20 {
                let x = i as f32 / 20.0;
                let v = p.denormalize(x);
                assert!((p.min..=p.max).contains(&v), "{}", p.id);
                let again = p.denormalize(p.normalize(v));
                assert!((again - v).abs() <= (p.max - p.min) * 1e-4, "{}: {v} became {again}", p.id);
            }
            assert_eq!(p.normalize(p.min - 1000.0), 0.0, "{}", p.id);
        }
    }

    #[test]
    fn exponential_controls_give_equal_ratios() {
        let cutoff = &PARAMS[index::FILTER_CUTOFF];
        let (a, b, c) = (cutoff.denormalize(0.25), cutoff.denormalize(0.5), cutoff.denormalize(0.75));
        assert!((b / a - c / b).abs() < 1e-3);
    }

    #[test]
    fn stepped_settings_land_on_whole_values() {
        let shape = &PARAMS[index::LFO_SHAPE];
        assert_eq!(shape.denormalize(0.4), 1.0);
        assert_eq!(shape.denormalize(1.0), 2.0);
    }

    #[test]
    fn the_harmonic_defaults_are_a_saw() {
        let v = ParamValues::default();
        for n in 1..=16 {
            let got = v.get(index::H01 + n - 1);
            assert!((got - 1.0 / n as f32).abs() < 1e-6, "harmonic {n}");
        }
    }

    #[test]
    fn values_save_by_id_and_survive_exactly() {
        let mut v = ParamValues::default();
        v.set(index::FILTER_CUTOFF, 1234.5679);
        v.set(index::LFO_RATE, 0.12345679);
        let text = serde_json::to_string(&v).unwrap();
        assert!(text.contains("\"synth/filter.cutoff\""));
        assert_eq!(serde_json::from_str::<ParamValues>(&text).unwrap(), v);
    }

    #[test]
    fn a_setting_missing_from_a_file_takes_its_default() {
        let v: ParamValues = serde_json::from_str(r#"{"synth/noise.level":0.5}"#).unwrap();
        assert_eq!(v.get(index::NOISE_LEVEL), 0.5);
        assert_eq!(v.get(index::AMP_SUSTAIN), 0.8);
    }

    #[test]
    fn an_unknown_setting_is_an_error_and_not_silently_dropped() {
        let e = serde_json::from_str::<ParamValues>(r#"{"synth/from.the.future":1}"#).unwrap_err();
        assert!(e.to_string().contains("synth/from.the.future"));
    }

    #[test]
    fn set_keeps_values_in_range() {
        let mut v = ParamValues::default();
        v.set(index::AMP_SUSTAIN, 9.0);
        assert_eq!(v.get(index::AMP_SUSTAIN), 1.0);
    }
}
