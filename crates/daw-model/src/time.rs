//! Musical time. Positions are integer ticks; frames are computed from the tick each time with
//! exact integer arithmetic, so rounding cannot accumulate however long the song is.

use serde::{Deserialize, Serialize};

/// A position or length in ticks.
pub type Tick = u64;

pub const TICKS_PER_BEAT: Tick = 960;
pub const BEATS_PER_BAR: Tick = 4;
pub const TICKS_PER_BAR: Tick = TICKS_PER_BEAT * BEATS_PER_BAR;

const MILLIS_PER_MINUTE: u128 = 60_000;

/// A constant tempo, stored in thousandths of a BPM. Always positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Tempo {
    millibpm: u32,
}

impl Tempo {
    pub const MIN_BPM: f64 = 20.0;
    pub const MAX_BPM: f64 = 400.0;

    /// The nearest tempo to `bpm` within the allowed range.
    pub fn from_bpm(bpm: f64) -> Self {
        let clamped = bpm.clamp(Self::MIN_BPM, Self::MAX_BPM);
        Self {
            millibpm: (clamped * 1000.0).round() as u32,
        }
    }

    pub fn bpm(self) -> f64 {
        self.millibpm as f64 / 1000.0
    }

    pub fn millibpm(self) -> u32 {
        self.millibpm
    }

    /// The last frame at or before `tick`'s exact position, so nothing sounds ahead of its place.
    pub fn tick_to_frame(self, tick: Tick, rate: u32) -> u64 {
        let numerator = tick as u128 * MILLIS_PER_MINUTE * rate as u128;
        let denominator = TICKS_PER_BEAT as u128 * self.millibpm as u128;
        (numerator / denominator) as u64
    }

    /// The tick in effect at `frame`.
    pub fn frame_to_tick(self, frame: u64, rate: u32) -> Tick {
        let numerator = frame as u128 * TICKS_PER_BEAT as u128 * self.millibpm as u128;
        let denominator = MILLIS_PER_MINUTE * rate as u128;
        (numerator / denominator) as Tick
    }
}

impl Default for Tempo {
    fn default() -> Self {
        Self::from_bpm(120.0)
    }
}

impl TryFrom<u32> for Tempo {
    type Error = String;

    fn try_from(millibpm: u32) -> Result<Self, String> {
        let bpm = millibpm as f64 / 1000.0;
        if (Self::MIN_BPM..=Self::MAX_BPM).contains(&bpm) {
            Ok(Self { millibpm })
        } else {
            Err(format!("tempo {bpm} BPM is outside the allowed range"))
        }
    }
}

impl From<Tempo> for u32 {
    fn from(t: Tempo) -> u32 {
        t.millibpm
    }
}

/// A position as people read it. Bar and beat count from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarPosition {
    pub bar: u64,
    pub beat: u64,
    pub tick_in_beat: Tick,
}

impl BarPosition {
    pub fn from_tick(tick: Tick) -> Self {
        Self {
            bar: tick / TICKS_PER_BAR + 1,
            beat: (tick % TICKS_PER_BAR) / TICKS_PER_BEAT + 1,
            tick_in_beat: tick % TICKS_PER_BEAT,
        }
    }

    pub fn to_tick(self) -> Tick {
        (self.bar - 1) * TICKS_PER_BAR + (self.beat - 1) * TICKS_PER_BEAT + self.tick_in_beat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    #[test]
    fn a_bar_at_120_bpm_is_two_seconds() {
        assert_eq!(Tempo::from_bpm(120.0).tick_to_frame(TICKS_PER_BAR, RATE), 96_000);
    }

    /// The frame is exact at any distance: never early, and less than one frame late.
    #[test]
    fn rounding_does_not_grow_over_long_songs() {
        let tempo = Tempo::from_bpm(118.97);
        let (per_tick_num, per_tick_den) = (
            MILLIS_PER_MINUTE * RATE as u128,
            TICKS_PER_BEAT as u128 * tempo.millibpm() as u128,
        );
        // Up to about two days of music.
        for bar in (0..=10_000_000u64).step_by(99_991) {
            let tick = bar * TICKS_PER_BAR + bar % 960;
            let frame = tempo.tick_to_frame(tick, RATE) as u128;
            let exact = tick as u128 * per_tick_num;
            assert!(frame * per_tick_den <= exact, "early at bar {bar}");
            assert!((frame + 1) * per_tick_den > exact, "late at bar {bar}");
        }
    }

    #[test]
    fn computing_from_the_tick_differs_from_adding_rounded_steps() {
        // What this design avoids: summing rounded per-beat lengths drifts away from the truth.
        let tempo = Tempo::from_bpm(118.97);
        let beats = 100_000;
        let one_beat = tempo.tick_to_frame(TICKS_PER_BEAT, RATE);
        let exact = tempo.tick_to_frame(beats * TICKS_PER_BEAT, RATE);
        assert!(exact - one_beat * beats > 1000, "the naive sum is far behind");
    }

    #[test]
    fn frames_never_go_backwards() {
        let tempo = Tempo::from_bpm(133.333);
        let mut last = 0;
        for tick in 0..200_000 {
            let frame = tempo.tick_to_frame(tick, RATE);
            assert!(frame >= last);
            last = frame;
        }
    }

    #[test]
    fn frame_and_tick_round_trip_within_one_tick() {
        for bpm in [20.0, 59.48, 118.97, 120.0, 178.45, 400.0] {
            let tempo = Tempo::from_bpm(bpm);
            for tick in (0..5_000_000).step_by(7919) {
                let back = tempo.frame_to_tick(tempo.tick_to_frame(tick, RATE), RATE);
                let tick_lengths = TICKS_PER_BEAT as f64 * bpm / 60.0 / RATE as f64;
                assert!(back <= tick, "{bpm}: {back} after {tick}");
                assert!((tick - back) as f64 <= tick_lengths + 1.0, "{bpm}: {back} far from {tick}");
            }
        }
    }

    #[test]
    fn a_tempo_change_moves_frames_and_not_ticks() {
        let tick = 16 * TICKS_PER_BAR;
        let fast = Tempo::from_bpm(120.0).tick_to_frame(tick, RATE);
        let slow = Tempo::from_bpm(90.0).tick_to_frame(tick, RATE);
        assert_eq!(fast, 32 * RATE as u64);
        assert_eq!(slow * 3, fast * 4);
    }

    #[test]
    fn bar_positions_read_from_one() {
        let p = BarPosition::from_tick(4 * TICKS_PER_BAR + 2 * TICKS_PER_BEAT + 5);
        assert_eq!(p, BarPosition { bar: 5, beat: 3, tick_in_beat: 5 });
        assert_eq!(p.to_tick(), 4 * TICKS_PER_BAR + 2 * TICKS_PER_BEAT + 5);
        assert_eq!(BarPosition::from_tick(0), BarPosition { bar: 1, beat: 1, tick_in_beat: 0 });
    }

    #[test]
    fn tempo_stays_in_range() {
        assert_eq!(Tempo::from_bpm(1.0).bpm(), Tempo::MIN_BPM);
        assert_eq!(Tempo::from_bpm(1e6).bpm(), Tempo::MAX_BPM);
        assert!(serde_json::from_str::<Tempo>("0").is_err(), "a zero tempo would divide by zero");
        assert_eq!(serde_json::from_str::<Tempo>("118970").unwrap(), Tempo::from_bpm(118.97));
    }
}
