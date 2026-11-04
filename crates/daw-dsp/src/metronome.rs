//! A click on every beat, placed from the song position. Heard on a separate bus and never exported.

use std::f32::consts::TAU;

use daw_model::Tempo;
use daw_model::time::{BEATS_PER_BAR, TICKS_PER_BEAT};

const BAR_HZ: f32 = 1760.0;
const BEAT_HZ: f32 = 1320.0;
const CLICK_SECONDS: f32 = 0.02;
const LEVEL: f32 = 0.25;

pub struct Metronome {
    rate: f32,
    phase: f32,
    phase_step: f32,
    env: f32,
    env_step: f32,
}

impl Metronome {
    pub fn new(rate: u32) -> Self {
        let rate = rate as f32;
        Self {
            rate,
            phase: 0.0,
            phase_step: 0.0,
            env: 0.0,
            env_step: 1.0 / (CLICK_SECONDS * rate),
        }
    }

    /// Stops any click in progress, for a jump to another position.
    pub fn reset(&mut self) {
        self.env = 0.0;
    }

    /// Adds clicks for the frames from `position` on, in two buffers of the same length.
    pub fn add_to(&mut self, position: u64, tempo: Tempo, out_l: &mut [f32], out_r: &mut [f32]) {
        let rate = self.rate as u32;
        // The first beat at or after this position.
        let mut beat = tempo.frame_to_tick(position, rate) / TICKS_PER_BEAT;
        let mut next = tempo.tick_to_frame(beat * TICKS_PER_BEAT, rate);
        if next < position {
            beat += 1;
            next = tempo.tick_to_frame(beat * TICKS_PER_BEAT, rate);
        }
        for (i, (l, r)) in out_l.iter_mut().zip(out_r.iter_mut()).enumerate() {
            let frame = position + i as u64;
            if frame == next {
                let hz = if beat.is_multiple_of(BEATS_PER_BAR) { BAR_HZ } else { BEAT_HZ };
                self.phase = 0.0;
                self.phase_step = hz / self.rate;
                self.env = 1.0;
                beat += 1;
                next = tempo.tick_to_frame(beat * TICKS_PER_BEAT, rate);
            }
            if self.env > 0.0 {
                let out = (self.phase * TAU).sin() * self.env * self.env * LEVEL;
                *l += out;
                *r += out;
                self.phase = (self.phase + self.phase_step).fract();
                self.env = (self.env - self.env_step).max(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn clicks(tempo: Tempo, start: u64, frames: usize, buffer: usize) -> Vec<f32> {
        let mut m = Metronome::new(RATE);
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        let mut done = 0;
        while done < frames {
            let end = (done + buffer).min(frames);
            m.add_to(start + done as u64, tempo, &mut l[done..end], &mut r[done..end]);
            done = end;
        }
        l
    }

    /// Where each click begins: the first sound after a stretch of silence.
    fn onsets(s: &[f32]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut silent_for = usize::MAX;
        for (i, v) in s.iter().enumerate() {
            if *v != 0.0 {
                if silent_for > 100 {
                    // The sine starts from zero, so the first non-zero sample is one after the click.
                    out.push(i - 1);
                }
                silent_for = 0;
            } else {
                silent_for = silent_for.saturating_add(1);
            }
        }
        out
    }

    #[test]
    fn clicks_land_on_beats() {
        let out = clicks(Tempo::from_bpm(120.0), 0, 96_000, 256);
        assert_eq!(onsets(&out), vec![0, 24_000, 48_000, 72_000]);
    }

    #[test]
    fn clicks_stay_exact_at_any_tempo_and_position() {
        let tempo = Tempo::from_bpm(118.97);
        let beat_9000 = tempo.tick_to_frame(9000 * TICKS_PER_BEAT, RATE);
        let out = clicks(tempo, beat_9000 - 100, 2_000, 64);
        assert_eq!(onsets(&out), vec![100]);
    }

    #[test]
    fn a_buffer_ending_on_a_beat_does_not_lose_or_repeat_it() {
        let tempo = Tempo::from_bpm(120.0);
        let out = clicks(tempo, 0, 72_000, 24_000);
        assert_eq!(onsets(&out), vec![0, 24_000, 48_000]);
    }

    #[test]
    fn the_first_beat_of_a_bar_is_higher() {
        let out = clicks(Tempo::from_bpm(120.0), 0, 48_000, 256);
        let crossings = |s: &[f32]| s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!(crossings(&out[..900]) > crossings(&out[24_000..24_900]));
    }
}
