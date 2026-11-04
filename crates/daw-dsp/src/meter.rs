//! What a track publishes for the interface while it plays, without locks. Each track keeps the same
//! one across edits, and readers may lose or tear what they read, which a display doesn't mind.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

#[derive(Debug, Default)]
pub struct MeterCell(AtomicU32);

impl MeterCell {
    /// Keeps the highest value since the last [`MeterCell::take`]. Safe on the audio thread.
    pub fn record(&self, peak: f32) {
        let _ = self.0.fetch_update(Relaxed, Relaxed, |held| {
            (peak > f32::from_bits(held)).then_some(peak.to_bits())
        });
    }

    /// The highest value since this was last called.
    pub fn take(&self) -> f32 {
        f32::from_bits(self.0.swap(0, Relaxed))
    }
}

/// How much recent sound a tap holds: long enough for the analysis to resolve low notes.
pub const TAP_FRAMES: usize = 4096;

/// The track's most recent sound, for the spectrum. One thread writes and any can read. A read that
/// overlaps a write gets a mix of old and new samples, which is harmless for a picture and is why
/// this holds no lock and never makes the audio thread wait.
#[derive(Debug)]
pub struct AudioTap {
    samples: Box<[AtomicU32]>,
    written: AtomicU64,
}

impl Default for AudioTap {
    fn default() -> Self {
        Self { samples: (0..TAP_FRAMES).map(|_| AtomicU32::new(0)).collect(), written: AtomicU64::new(0) }
    }
}

impl AudioTap {
    /// Adds the two sides as one signal. Safe on the audio thread.
    pub fn push(&self, left: &[f32], right: &[f32]) {
        let mut at = self.written.load(Relaxed);
        for (l, r) in left.iter().zip(right) {
            self.samples[at as usize % TAP_FRAMES].store(((l + r) * 0.5).to_bits(), Relaxed);
            at += 1;
        }
        self.written.store(at, Relaxed);
    }

    /// Fills `out` with the most recent samples, oldest first. `out` can't be longer than the tap.
    pub fn latest(&self, out: &mut [f32]) {
        let end = self.written.load(Relaxed);
        let start = end.wrapping_sub(out.len() as u64);
        for (i, sample) in out.iter_mut().enumerate() {
            *sample = f32::from_bits(self.samples[start.wrapping_add(i as u64) as usize % TAP_FRAMES].load(Relaxed));
        }
    }
}

/// Everything one track publishes.
#[derive(Debug, Default)]
pub struct TrackTaps {
    /// The track's peak after its level, as a linear level where 1 is full scale.
    pub meter: MeterCell,
    /// The most the compressor has turned the track down, in dB.
    pub reduction: MeterCell,
    /// The sound after the EQ.
    pub audio: AudioTap,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_holds_the_highest_peak_until_read() {
        let m = MeterCell::default();
        m.record(0.5);
        m.record(0.25);
        assert_eq!(m.take(), 0.5);
        assert_eq!(m.take(), 0.0, "and starts again");
    }

    #[test]
    fn a_tap_gives_back_the_most_recent_sound_in_order() {
        let tap = AudioTap::default();
        let samples: Vec<f32> = (0..TAP_FRAMES + 100).map(|i| i as f32).collect();
        for chunk in samples.chunks(32) {
            tap.push(chunk, chunk);
        }
        let mut out = vec![0.0; 8];
        tap.latest(&mut out);
        let expected: Vec<f32> = samples[samples.len() - 8..].to_vec();
        assert_eq!(out, expected);
    }

    #[test]
    fn a_tap_that_has_heard_little_reads_as_silence_before_that() {
        let tap = AudioTap::default();
        tap.push(&[1.0], &[1.0]);
        let mut out = vec![9.0; 4];
        tap.latest(&mut out);
        assert_eq!(out, vec![0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_tap_sums_the_two_sides() {
        let tap = AudioTap::default();
        tap.push(&[1.0], &[0.5]);
        let mut out = [0.0];
        tap.latest(&mut out);
        assert_eq!(out, [0.75]);
    }
}
