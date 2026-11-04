//! The drum sounds a drum track can hold. A hit is an ordinary note whose pitch names its sound, using
//! the General MIDI numbers, so hits edit, undo and save exactly as notes do.

use crate::registry::index;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumSound {
    Kick,
    Snare,
    ClosedHat,
    OpenHat,
}

impl DrumSound {
    /// In the order the drum grid shows them, from the top.
    pub const ALL: [DrumSound; 4] = [Self::OpenHat, Self::ClosedHat, Self::Snare, Self::Kick];

    pub const fn pitch(self) -> u8 {
        match self {
            Self::Kick => 36,
            Self::Snare => 38,
            Self::ClosedHat => 42,
            Self::OpenHat => 46,
        }
    }

    pub fn from_pitch(pitch: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.pitch() == pitch)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Kick => "Kick",
            Self::Snare => "Snare",
            Self::ClosedHat => "Closed hi-hat",
            Self::OpenHat => "Open hi-hat",
        }
    }

    /// The first of this sound's settings, in the registry's order: pitch, length, tone, level.
    pub const fn first_param(self) -> usize {
        match self {
            Self::Kick => index::KICK_PITCH,
            Self::Snare => index::SNARE_PITCH,
            Self::ClosedHat => index::CLOSED_HAT_PITCH,
            Self::OpenHat => index::OPEN_HAT_PITCH,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::PARAMS;

    #[test]
    fn a_pitch_names_a_sound_and_back() {
        for sound in DrumSound::ALL {
            assert_eq!(DrumSound::from_pitch(sound.pitch()), Some(sound));
        }
        assert_eq!(DrumSound::from_pitch(60), None);
    }

    #[test]
    fn every_sound_has_pitch_length_tone_and_level_in_that_order() {
        for sound in DrumSound::ALL {
            let first = sound.first_param();
            let prefix = PARAMS[first].id.rsplit_once('.').unwrap().0;
            for (offset, suffix) in ["pitch", "length", "tone", "level"].iter().enumerate() {
                assert_eq!(PARAMS[first + offset].id, format!("{prefix}.{suffix}"));
            }
        }
    }
}
