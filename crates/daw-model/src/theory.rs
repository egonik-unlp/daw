//! The little music theory the app needs: keys, note names, and plain-language descriptions.

use crate::song::{Chord, ChordQuality, Key, Mode};
use crate::text::Language;

const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
const SHARP_NAMES: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
const FLAT_NAMES: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B"];
const SOLFEGE_SHARP_NAMES: [&str; 12] = ["Do", "Do♯", "Re", "Re♯", "Mi", "Fa", "Fa♯", "Sol", "Sol♯", "La", "La♯", "Si"];
const SOLFEGE_FLAT_NAMES: [&str; 12] = ["Do", "Re♭", "Re", "Mi♭", "Mi", "Fa", "Sol♭", "Sol", "La♭", "La", "Si♭", "Si"];

/// The pitch class of `pitch`: 0 is C, 11 is B.
pub fn pitch_class(pitch: u8) -> u8 {
    pitch % 12
}

/// "5th" in English, "5.ª" in Spanish, where it agrees with "la nota".
fn ordinal(n: u8, language: Language) -> String {
    let suffix = match (language, n) {
        (Language::Spanish, _) => ".ª",
        (Language::English, 1) => "st",
        (Language::English, 2) => "nd",
        (Language::English, 3) => "rd",
        (Language::English, _) => "th",
    };
    format!("{n}{suffix}")
}

impl ChordQuality {
    /// Semitones above the root of its three notes.
    pub fn intervals(self) -> [u8; 3] {
        match self {
            Self::Major => [0, 4, 7],
            Self::Minor => [0, 3, 7],
            Self::Diminished => [0, 3, 6],
        }
    }

    /// Spanish writes a diminished chord out, as in "Sidim".
    fn suffix(self, language: Language) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => language.pick("°", "dim"),
        }
    }
}

impl Chord {
    /// Which note of the chord this is: 1, 3 or 5. `None` if it isn't in the chord, and so is tense.
    pub fn place_of(&self, pitch: u8) -> Option<u8> {
        let above_root = (pitch_class(pitch) + 12 - self.root) % 12;
        let index = self.quality.intervals().iter().position(|i| *i == above_root)?;
        Some(index as u8 * 2 + 1)
    }

    pub fn contains(&self, pitch: u8) -> bool {
        self.place_of(pitch).is_some()
    }
}

impl Key {
    /// A chord's name, spelled the way this key would, for example "Am" or "B♭", or "Lam" or "Si♭".
    pub fn chord_name(self, root: u8, quality: ChordQuality, language: Language) -> String {
        format!("{}{}", self.pitch_class_name(root, language), quality.suffix(language))
    }

    /// The seven chords built on the notes of this key, which are the natural ones to reach for.
    pub fn chords(self) -> [(u8, ChordQuality); 7] {
        let scale = self.scale();
        std::array::from_fn(|degree| {
            let note = |steps: usize| scale[(degree + steps) % 7] as i32 + 12 * ((degree + steps) / 7) as i32;
            let third = note(2) - note(0);
            let fifth = note(4) - note(0);
            let quality = match (third, fifth) {
                (4, _) => ChordQuality::Major,
                (_, 6) => ChordQuality::Diminished,
                _ => ChordQuality::Minor,
            };
            ((self.root + scale[degree]) % 12, quality)
        })
    }

    /// What a note is in this key and over this chord, in plain language.
    pub fn describe_over(self, pitch: u8, chord: Option<&Chord>, language: Language) -> String {
        let in_key = self.describe(pitch, language);
        let Some(chord) = chord else {
            return in_key;
        };
        let name = self.chord_name(chord.root, chord.quality, language);
        let place = chord.place_of(pitch).map(|p| ordinal(p, language));
        match (place, language) {
            (Some(place), Language::English) => format!("{in_key}, stable over {name} (its {place})"),
            (Some(place), Language::Spanish) => format!("{in_key}, estable sobre {name} (su {place})"),
            (None, Language::English) => format!("{in_key}, tense over {name}"),
            (None, Language::Spanish) => format!("{in_key}, tensa sobre {name}"),
        }
    }

    /// Semitones above the root of each of the seven notes.
    pub fn scale(self) -> [u8; 7] {
        match self.mode {
            Mode::Major => MAJOR,
            Mode::Minor => MINOR,
        }
    }

    /// Which note of the key this is, from 1 to 7, or `None` if it's out of key.
    pub fn degree_of(self, pitch: u8) -> Option<u8> {
        let above_root = (pitch_class(pitch) + 12 - self.root) % 12;
        self.scale().iter().position(|s| *s == above_root).map(|i| i as u8 + 1)
    }

    pub fn contains(self, pitch: u8) -> bool {
        self.degree_of(pitch).is_some()
    }

    /// The note `degree` steps above the key's root, counting from 0, with the root in `octave`.
    /// Middle C is in octave 4. `None` if that falls outside the range of notes.
    pub fn pitch_of_degree(self, degree: usize, octave: i32) -> Option<u8> {
        let scale = self.scale();
        let extra_octaves = (degree / 7) as i32;
        let pitch = (octave + extra_octaves + 1) * 12 + self.root as i32 + scale[degree % 7] as i32;
        u8::try_from(pitch).ok().filter(|p| *p <= 127)
    }

    /// Whether this key is written with flats. A key's relative major decides.
    fn uses_flats(self) -> bool {
        let major_root = match self.mode {
            Mode::Major => self.root,
            Mode::Minor => (self.root + 3) % 12,
        };
        // F, B♭, E♭, A♭, D♭, G♭.
        matches!(major_root, 5 | 10 | 3 | 8 | 1 | 6)
    }

    fn pitch_class_name(self, pc: u8, language: Language) -> &'static str {
        let names = match (language, self.uses_flats()) {
            (Language::English, false) => SHARP_NAMES,
            (Language::English, true) => FLAT_NAMES,
            (Language::Spanish, false) => SOLFEGE_SHARP_NAMES,
            (Language::Spanish, true) => SOLFEGE_FLAT_NAMES,
        };
        names[pc as usize % 12]
    }

    /// For example "A minor", or "La menor".
    pub fn name(self, language: Language) -> String {
        let mode = match self.mode {
            Mode::Major => language.pick("major", "mayor"),
            Mode::Minor => language.pick("minor", "menor"),
        };
        format!("{} {mode}", self.pitch_class_name(self.root, language))
    }

    /// For example "G♯4", or "Sol♯4", spelled the way this key would. Octaves are numbered the same
    /// in both languages, so middle C is C4 and Do4.
    pub fn pitch_name(self, pitch: u8, language: Language) -> String {
        let octave = pitch as i32 / 12 - 1;
        format!("{}{octave}", self.pitch_class_name(pitch_class(pitch), language))
    }

    /// What a note is in this key, in plain language.
    pub fn describe(self, pitch: u8, language: Language) -> String {
        let name = self.pitch_name(pitch, language);
        let key = self.name(language);
        match (self.degree_of(pitch), language) {
            (Some(degree), Language::English) => format!("{name}: the {} of {key}", ordinal(degree, language)),
            (Some(degree), Language::Spanish) => format!("{name}: la {} de {key}", ordinal(degree, language)),
            (None, Language::English) => format!("{name}: not in {key}"),
            (None, Language::Spanish) => format!("{name}: no está en {key}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: Language = Language::English;
    const ES: Language = Language::Spanish;

    const C_MAJOR: Key = Key { root: 0, mode: Mode::Major };
    const A_MINOR: Key = Key { root: 9, mode: Mode::Minor };
    const D_MAJOR: Key = Key { root: 2, mode: Mode::Major };

    const C: Chord = Chord { start: 0, root: 0, quality: ChordQuality::Major };
    const F: Chord = Chord { start: 0, root: 5, quality: ChordQuality::Major };

    #[test]
    fn f_major_in_a_minor_makes_f_a_and_c_stable() {
        for pitch in [65, 69, 72, 77] {
            assert!(F.contains(pitch), "{pitch}");
        }
        for pitch in [62, 64, 67, 71] {
            assert!(!F.contains(pitch), "{pitch} is in the key but tense");
            assert!(A_MINOR.contains(pitch));
        }
    }

    #[test]
    fn a_selected_note_is_described_against_key_and_chord() {
        assert_eq!(C_MAJOR.describe_over(67, Some(&C), EN), "G4: the 5th of C major, stable over C (its 5th)");
        assert_eq!(C_MAJOR.describe_over(71, Some(&C), EN), "B4: the 7th of C major, tense over C");
        assert_eq!(A_MINOR.describe_over(69, Some(&F), EN), "A4: the 1st of A minor, stable over F (its 3rd)");
        assert_eq!(C_MAJOR.describe_over(61, Some(&C), EN), "C♯4: not in C major, tense over C");
        assert_eq!(C_MAJOR.describe_over(67, None, EN), "G4: the 5th of C major");
    }

    #[test]
    fn chords_are_named_the_way_the_key_spells_them() {
        assert_eq!(C_MAJOR.chord_name(9, ChordQuality::Minor, EN), "Am");
        assert_eq!(C_MAJOR.chord_name(11, ChordQuality::Diminished, EN), "B°");
        let f_major = Key { root: 5, mode: Mode::Major };
        assert_eq!(f_major.chord_name(10, ChordQuality::Major, EN), "B♭");
    }

    #[test]
    fn a_key_offers_its_own_seven_chords() {
        let names = |key: Key| key.chords().map(|(root, quality)| key.chord_name(root, quality, EN));
        assert_eq!(names(C_MAJOR), ["C", "Dm", "Em", "F", "G", "Am", "B°"]);
        assert_eq!(names(A_MINOR), ["Am", "B°", "C", "Dm", "Em", "F", "G"]);
        assert_eq!(names(D_MAJOR), ["D", "Em", "F♯m", "G", "A", "Bm", "C♯°"]);
    }

    #[test]
    fn notes_of_a_key_count_from_its_root() {
        assert_eq!(C_MAJOR.degree_of(60), Some(1));
        assert_eq!(C_MAJOR.degree_of(67), Some(5));
        assert_eq!(C_MAJOR.degree_of(61), None);
        assert_eq!(A_MINOR.degree_of(69), Some(1));
        assert_eq!(A_MINOR.degree_of(72), Some(3), "C is the 3rd of A minor");
        assert_eq!(A_MINOR.degree_of(68), None, "G♯ isn't in natural minor");
    }

    #[test]
    fn a_minor_keys_play_a_b_c() {
        let names: Vec<String> = (0..3)
            .map(|d| A_MINOR.pitch_name(A_MINOR.pitch_of_degree(d, 4).unwrap(), EN))
            .collect();
        assert_eq!(names, ["A4", "B4", "C5"]);
    }

    #[test]
    fn d_major_starts_on_d() {
        assert_eq!(D_MAJOR.pitch_name(D_MAJOR.pitch_of_degree(0, 4).unwrap(), EN), "D4");
    }

    #[test]
    fn middle_c_is_in_octave_4() {
        assert_eq!(C_MAJOR.pitch_of_degree(0, 4), Some(60));
        assert_eq!(C_MAJOR.pitch_name(60, EN), "C4");
    }

    #[test]
    fn every_key_produces_only_its_own_notes() {
        for root in 0..12 {
            for mode in [Mode::Major, Mode::Minor] {
                let key = Key { root, mode };
                for degree in 0..7 {
                    let pitch = key.pitch_of_degree(degree, 4).unwrap();
                    assert_eq!(key.degree_of(pitch), Some(degree as u8 + 1), "{}", key.name(EN));
                }
            }
        }
    }

    #[test]
    fn notes_outside_the_range_are_refused() {
        assert_eq!(C_MAJOR.pitch_of_degree(0, 10), None, "above the top");
        assert_eq!(C_MAJOR.pitch_of_degree(0, -2), None, "below the bottom");
        assert_eq!(C_MAJOR.pitch_of_degree(0, -1), Some(0));
    }

    #[test]
    fn names_use_the_spelling_of_the_key() {
        assert_eq!(A_MINOR.pitch_name(68, EN), "G♯4");
        assert_eq!(C_MAJOR.pitch_name(66, EN), "F♯4");
        assert_eq!(Key { root: 5, mode: Mode::Major }.pitch_name(70, EN), "B♭4");
        assert_eq!(Key { root: 2, mode: Mode::Minor }.pitch_name(70, EN), "B♭4");
        assert_eq!(Key { root: 10, mode: Mode::Major }.name(EN), "B♭ major");
    }

    #[test]
    fn descriptions_are_plain() {
        assert_eq!(C_MAJOR.describe(67, EN), "G4: the 5th of C major");
        assert_eq!(A_MINOR.describe(69, EN), "A4: the 1st of A minor");
        assert_eq!(A_MINOR.describe(68, EN), "G♯4: not in A minor");
    }

    #[test]
    fn spanish_names_notes_do_re_mi_with_middle_c_as_do4() {
        assert_eq!(C_MAJOR.pitch_of_degree(0, 4), Some(60));
        assert_eq!(C_MAJOR.pitch_name(60, ES), "Do4");
        assert_eq!(C_MAJOR.pitch_name(67, ES), "Sol4");
        let g_major = Key { root: 7, mode: Mode::Major };
        assert_eq!(g_major.pitch_name(66, ES), "Fa♯4");
        let f_major = Key { root: 5, mode: Mode::Major };
        assert_eq!(f_major.pitch_name(70, ES), "Si♭4");
        assert_eq!(f_major.chord_name(10, ChordQuality::Major, ES), "Si♭");
    }

    #[test]
    fn spanish_names_keys_and_chords() {
        assert_eq!(A_MINOR.name(ES), "La menor");
        assert_eq!(Key { root: 3, mode: Mode::Major }.name(ES), "Mi♭ mayor");
        assert_eq!(C_MAJOR.chord_name(0, ChordQuality::Major, ES), "Do");
        assert_eq!(C_MAJOR.chord_name(9, ChordQuality::Minor, ES), "Lam");
        assert_eq!(C_MAJOR.chord_name(11, ChordQuality::Diminished, ES), "Sidim");
        let names = |key: Key| key.chords().map(|(root, quality)| key.chord_name(root, quality, ES));
        assert_eq!(names(C_MAJOR), ["Do", "Rem", "Mim", "Fa", "Sol", "Lam", "Sidim"]);
    }

    #[test]
    fn spanish_descriptions_are_plain() {
        assert_eq!(C_MAJOR.describe_over(67, Some(&C), ES), "Sol4: la 5.ª de Do mayor, estable sobre Do (su 5.ª)");
        assert_eq!(C_MAJOR.describe_over(71, Some(&C), ES), "Si4: la 7.ª de Do mayor, tensa sobre Do");
        assert_eq!(C_MAJOR.describe_over(61, None, ES), "Do♯4: no está en Do mayor");
        assert_eq!(A_MINOR.describe(69, ES), "La4: la 1.ª de La menor");
    }
}
