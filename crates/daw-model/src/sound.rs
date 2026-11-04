//! A synth sound: every synth setting, by id. The same shape in a file, in the starting set, and in
//! what the sound-matching prototype writes. A project embeds its settings, so a sound file is only
//! for moving a sound between projects.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::registry::{PARAMS, ParamValues, Scope, index, index_of};
use crate::song::Track;
use crate::text::{Language, Message, SoundProblem};

pub const SOUND_FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct SoundFile {
    format_version: u32,
    name: String,
    settings: BTreeMap<String, f32>,
}

/// One of the starting sounds: only what differs from a new track.
pub struct StartingSound {
    /// The English name. It is also what a project stores, so it never changes once shipped.
    pub name: &'static str,
    pub description: &'static str,
    /// The name and description in Spanish.
    pub es: (&'static str, &'static str),
    pub settings: &'static [(usize, f32)],
}

const H: [usize; 16] = [
    index::H01, index::H02, index::H03, index::H04, index::H05, index::H06, index::H07, index::H08,
    index::H09, index::H10, index::H11, index::H12, index::H13, index::H14, index::H15, index::H16,
];

/// A first guess at each, to be tuned by ear.
pub static STARTING_SOUNDS: &[StartingSound] = &[
    StartingSound {
        name: "Plain",
        description: "The synth with nothing changed: buzzy and even.",
        es: ("Simple", "El sintetizador sin ningún cambio: zumbón y parejo."),
        settings: &[],
    },
    StartingSound {
        name: "Warm pluck",
        description: "Starts bright and quickly mellows, like a plucked string.",
        es: ("Pulsado cálido", "Arranca brillante y se suaviza rápido, como una cuerda pulsada."),
        settings: &[
            (index::FILTER_CUTOFF, 900.0),
            (index::FILTER_ENV_AMOUNT, 2.5),
            (index::FILTER_ATTACK, 0.002),
            (index::FILTER_DECAY, 0.3),
            (index::FILTER_SUSTAIN, 0.0),
            (index::AMP_ATTACK, 0.002),
            (index::AMP_DECAY, 0.7),
            (index::AMP_SUSTAIN, 0.0),
            (index::AMP_RELEASE, 0.25),
        ],
    },
    StartingSound {
        name: "Soft pad",
        description: "Fades in slowly and stays wide and gentle, for held chords.",
        es: ("Colchón suave", "Entra despacio y se queda amplio y suave, para acordes largos."),
        settings: &[
            (index::HARMONIC_TILT, -12.0),
            (index::FILTER_CUTOFF, 1_800.0),
            (index::AMP_ATTACK, 0.5),
            (index::AMP_DECAY, 1.0),
            (index::AMP_SUSTAIN, 0.8),
            (index::AMP_RELEASE, 1.2),
            (index::LFO_RATE, 0.4),
            (index::LFO_AMP, 0.1),
            (index::UNISON_COUNT, 2.0),
            (index::UNISON_DETUNE, 10.0),
            (index::UNISON_SPREAD, 0.9),
            (index::SYNTH_LEVEL, 0.15),
        ],
    },
    StartingSound {
        name: "Round bass",
        description: "Low and solid, with little on top.",
        es: ("Bajo redondo", "Grave y firme, con poco arriba."),
        settings: &[
            (H[1], 0.5),
            (H[2], 0.15),
            (H[3], 0.05),
            (H[4], 0.0), (H[5], 0.0), (H[6], 0.0), (H[7], 0.0), (H[8], 0.0), (H[9], 0.0),
            (H[10], 0.0), (H[11], 0.0), (H[12], 0.0), (H[13], 0.0), (H[14], 0.0), (H[15], 0.0),
            (index::FILTER_CUTOFF, 1_200.0),
            (index::AMP_ATTACK, 0.003),
            (index::AMP_DECAY, 0.25),
            (index::AMP_SUSTAIN, 0.7),
            (index::AMP_RELEASE, 0.08),
            (index::SYNTH_LEVEL, 0.45),
        ],
    },
    StartingSound {
        name: "Bright lead",
        description: "Clear and forward, with a little vibrato, for melodies.",
        es: ("Solista brillante", "Claro y al frente, con un poco de vibrato, para melodías."),
        settings: &[
            (index::FILTER_CUTOFF, 6_000.0),
            (index::AMP_ATTACK, 0.01),
            (index::AMP_SUSTAIN, 0.9),
            (index::AMP_RELEASE, 0.15),
            (index::LFO_RATE, 5.5),
            (index::LFO_PITCH, 15.0),
            (index::UNISON_COUNT, 1.0),
            (index::UNISON_DETUNE, 6.0),
        ],
    },
    StartingSound {
        name: "Bell",
        description: "Strikes and rings away, with a glassy top.",
        es: ("Campana", "Golpea y se va apagando, con un brillo de cristal."),
        settings: &[
            (H[1], 0.2),
            (H[2], 0.5),
            (H[3], 0.1),
            (H[4], 0.3),
            (H[5], 0.05),
            (H[6], 0.2),
            (H[7], 0.0), (H[8], 0.1), (H[9], 0.0), (H[10], 0.0), (H[11], 0.05),
            (H[12], 0.0), (H[13], 0.0), (H[14], 0.0), (H[15], 0.0),
            (index::AMP_ATTACK, 0.001),
            (index::AMP_DECAY, 1.8),
            (index::AMP_SUSTAIN, 0.0),
            (index::AMP_RELEASE, 1.0),
        ],
    },
    StartingSound {
        name: "Breathy flute",
        description: "Mostly one soft tone with air around it.",
        es: ("Flauta con aire", "Casi un solo tono suave, con aire alrededor."),
        settings: &[
            (H[1], 0.25),
            (H[2], 0.1),
            (H[3], 0.03),
            (H[4], 0.0), (H[5], 0.0), (H[6], 0.0), (H[7], 0.0), (H[8], 0.0), (H[9], 0.0),
            (H[10], 0.0), (H[11], 0.0), (H[12], 0.0), (H[13], 0.0), (H[14], 0.0), (H[15], 0.0),
            (index::NOISE_LEVEL, 0.15),
            (index::AMP_ATTACK, 0.06),
            (index::AMP_SUSTAIN, 0.9),
            (index::AMP_RELEASE, 0.12),
            (index::LFO_RATE, 5.0),
            (index::LFO_PITCH, 12.0),
            (index::SYNTH_LEVEL, 0.4),
        ],
    },
];

impl StartingSound {
    /// The starting sound a project stores by this name, if it is one.
    pub fn stored_as(name: &str) -> Option<&'static StartingSound> {
        STARTING_SOUNDS.iter().find(|s| s.name == name)
    }

    pub fn name(&self, language: Language) -> &'static str {
        language.pick(self.name, self.es.0)
    }

    pub fn description(&self, language: Language) -> &'static str {
        language.pick(self.description, self.es.1)
    }

    /// All the synth settings of this sound.
    pub fn values(&self) -> ParamValues {
        let mut values = ParamValues::default();
        for &(setting, value) in self.settings {
            values.set(setting, value);
        }
        values
    }
}

/// A track's sound name as it is shown. Projects store a starting sound by its English name, so a
/// stored name that is one is shown in the current language, and any other, from a file, as it was
/// typed. A sound file named exactly like a starting sound in English is shown with that sound's
/// translated name, which is accepted.
pub fn shown_sound_name(stored: &str, language: Language) -> String {
    StartingSound::stored_as(stored).map_or_else(|| stored.to_string(), |s| s.name(language).to_string())
}

/// Puts a sound on a track: every synth setting, and nothing that belongs to its mix or its drums.
pub fn apply_sound(track: &mut Track, name: &str, values: &ParamValues) {
    for (i, def) in PARAMS.iter().enumerate() {
        if def.scope == Scope::Synth {
            track.params.0[i] = values.get(i);
        }
    }
    track.sound = Some(name.to_string());
}

/// The sound as a file's text.
pub fn sound_to_json(name: &str, values: &ParamValues) -> String {
    let settings = PARAMS
        .iter()
        .enumerate()
        .filter(|(_, def)| def.scope == Scope::Synth)
        .map(|(i, def)| (def.id.to_string(), values.get(i)))
        .collect();
    let file = SoundFile { format_version: SOUND_FORMAT_VERSION, name: name.to_string(), settings };
    serde_json::to_string_pretty(&file).expect("a sound is always serializable")
}

/// Reads a file's text. A setting the file doesn't mention takes its default, and one this version
/// doesn't know is an error, since dropping it would quietly make a different sound.
pub fn sound_from_json(text: &str) -> Result<(String, ParamValues), SoundProblem> {
    let file: SoundFile = serde_json::from_str(text).map_err(|e| SoundProblem::NotASoundFile(e.to_string()))?;
    if file.format_version > SOUND_FORMAT_VERSION {
        return Err(SoundProblem::TooNew);
    }
    let mut values = ParamValues::default();
    for (id, value) in file.settings {
        let Some(i) = index_of(&id) else {
            return Err(SoundProblem::UnknownSetting(id));
        };
        if PARAMS[i].scope != Scope::Synth {
            return Err(SoundProblem::ForeignSetting(id));
        }
        if !value.is_finite() {
            return Err(SoundProblem::UnusableSetting(id));
        }
        values.set(i, value);
    }
    Ok((file.name, values))
}

/// Saves through a temporary file, so a failure can't damage a sound that's already there.
pub fn save_sound(path: &Path, name: &str, values: &ParamValues) -> std::io::Result<()> {
    let temporary = path.with_extension("json.saving");
    std::fs::write(&temporary, sound_to_json(name, values))?;
    crate::file::replace(&temporary, path)
}

pub fn load_sound(path: &Path) -> Result<(String, ParamValues), Message> {
    let shown = || path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| Message::CantRead { path: shown(), error: e.to_string() })?;
    sound_from_json(&text).map_err(|why| Message::SoundCantLoad { path: shown(), why })
}

/// Harmonic levels of the plain shapes the oscillator level offers. All of them are only values of
/// the harmonic settings, so every level of the panel stays a view of the same thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Waveform {
    Saw,
    Square,
    Triangle,
}

impl Waveform {
    pub fn harmonics(self) -> [f32; 16] {
        std::array::from_fn(|i| {
            let n = (i + 1) as f32;
            let odd = (i + 1) % 2 == 1;
            match self {
                Self::Saw => 1.0 / n,
                Self::Square if odd => 1.0 / n,
                Self::Triangle if odd => 1.0 / (n * n),
                _ => 0.0,
            }
        })
    }

    /// How quickly the harmonics above the 16th fall away, in dB per octave.
    pub fn tilt(self) -> f32 {
        match self {
            Self::Saw | Self::Square => -6.0,
            Self::Triangle => -12.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use crate::registry::ParamKind;
    use crate::song::{TrackId, TrackKind};

    use super::*;

    #[test]
    fn the_starting_set_only_uses_synth_settings_with_legal_values() {
        let mut names = HashSet::new();
        assert!(STARTING_SOUNDS.len() >= 4);
        for sound in STARTING_SOUNDS {
            for language in Language::ALL {
                assert!(names.insert(sound.name(language)), "{} is taken", sound.name(language));
                assert!(sound.description(language).ends_with('.'), "{}", sound.name);
            }
            for &(setting, value) in sound.settings {
                let def = &PARAMS[setting];
                assert_eq!(def.scope, Scope::Synth, "{}: {}", sound.name, def.id);
                assert!((def.min..=def.max).contains(&value), "{}: {}", sound.name, def.id);
                if matches!(def.kind, ParamKind::Stepped { .. }) {
                    assert_eq!(value.fract(), 0.0, "{}: {}", sound.name, def.id);
                }
            }
        }
    }

    #[test]
    fn a_sound_touches_only_a_tracks_synth_settings() {
        let mut t = Track::new(TrackId(1), "T", TrackKind::Instrument);
        t.params.set(index::TRACK_LEVEL, -9.0);
        t.params.set(index::EQ_LOW_CUT, 300.0);
        t.params.set(index::KICK_LENGTH, 0.5);
        t.params.set(index::FILTER_RESONANCE, 0.9);
        let sound = &STARTING_SOUNDS[1];
        apply_sound(&mut t, sound.name, &sound.values());
        assert_eq!(t.params.get(index::TRACK_LEVEL), -9.0);
        assert_eq!(t.params.get(index::EQ_LOW_CUT), 300.0);
        assert_eq!(t.params.get(index::KICK_LENGTH), 0.5);
        assert_eq!(t.params.get(index::FILTER_RESONANCE), 0.0, "a setting the sound doesn't name takes its default");
        assert_eq!(t.params.get(index::FILTER_CUTOFF), 900.0);
        assert_eq!(t.sound.as_deref(), Some("Warm pluck"));
    }

    #[test]
    fn a_sound_file_round_trips_exactly_with_its_macros() {
        let mut values = STARTING_SOUNDS[2].values();
        values.set(index::MACRO_BODY, 0.37);
        values.set(index::FILTER_RESONANCE, 0.123_456_79);
        let text = sound_to_json("Mine", &values);
        assert!(!text.contains("mix/"), "a sound isn't a mix");
        let (name, read) = sound_from_json(&text).unwrap();
        assert_eq!(name, "Mine");
        for (i, def) in PARAMS.iter().enumerate() {
            if def.scope == Scope::Synth {
                assert_eq!(read.get(i), values.get(i), "{}", def.id);
            }
        }
    }

    #[test]
    fn a_bad_sound_file_says_why() {
        let why = |text: &str| {
            let why = sound_from_json(text).unwrap_err();
            Message::SoundCantLoad { path: "s.json".to_string(), why }.render(Language::English)
        };
        assert!(why("nonsense").contains("isn't a sound file"));
        let newer = r#"{"format_version":99,"name":"x","settings":{}}"#;
        assert!(why(newer).contains("newer"));
        let unknown = r#"{"format_version":1,"name":"x","settings":{"synth/from.the.future":1}}"#;
        assert!(why(unknown).contains("from.the.future"));
        let foreign = r#"{"format_version":1,"name":"x","settings":{"mix/level":1}}"#;
        assert!(why(foreign).contains("mix/level"));
    }

    #[test]
    fn a_missing_setting_takes_its_default() {
        let (_, v) = sound_from_json(r#"{"format_version":1,"name":"x","settings":{"synth/noise.level":0.5}}"#).unwrap();
        assert_eq!(v.get(index::NOISE_LEVEL), 0.5);
        assert_eq!(v.get(index::AMP_SUSTAIN), PARAMS[index::AMP_SUSTAIN].default);
    }

    #[test]
    fn waveforms_are_the_shapes_they_say() {
        assert_eq!(Waveform::Saw.harmonics()[2], 1.0 / 3.0);
        assert_eq!(Waveform::Square.harmonics()[1], 0.0);
        assert_eq!(Waveform::Square.harmonics()[2], 1.0 / 3.0);
        assert_eq!(Waveform::Triangle.harmonics()[2], 1.0 / 9.0);
        let def = &PARAMS[index::H01];
        for w in [Waveform::Saw, Waveform::Square, Waveform::Triangle] {
            assert!(w.harmonics().iter().all(|h| (def.min..=def.max).contains(h)));
        }
    }

    #[test]
    fn every_starting_sound_has_its_own_spanish_name_and_description() {
        for sound in STARTING_SOUNDS {
            let (name, description) = sound.es;
            assert!(!name.is_empty() && name != sound.name, "{}", sound.name);
            assert!(!description.is_empty() && description != sound.description, "{}", sound.name);
        }
    }

    #[test]
    fn a_stored_starting_sound_is_shown_in_the_current_language_and_a_file_as_typed() {
        assert_eq!(shown_sound_name("Warm pluck", Language::Spanish), "Pulsado cálido");
        assert_eq!(shown_sound_name("Warm pluck", Language::English), "Warm pluck");
        assert_eq!(shown_sound_name("My pad", Language::Spanish), "My pad");
        assert_eq!(shown_sound_name("Pulsado cálido", Language::English), "Pulsado cálido", "only the stored key counts");
    }
}
