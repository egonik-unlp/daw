//! Dropout detection for outputs that don't report them, such as WASAPI through `cpal`.
//!
//! Each callback says when its first frame will be heard. Without a dropout, that is when the
//! previous callback's last frame ends. When the app was late, the device played something else in
//! between, and this callback is heard later than that. Glitches that don't move the timestamps go
//! unseen, so the count can be lower than what happened. Platform-free and allocation-free.
//!
//! The expected time follows the timestamps slowly rather than jumping to each one, so it absorbs
//! jitter in when callbacks are timestamped and follows the drift between the device's clock and the
//! system clock, which would otherwise add up to a false gap every minute or two.

pub struct GapDetector {
    rate: u32,
    /// When the next callback should start being heard, in nanoseconds on the caller's clock.
    expected_ns: Option<i64>,
    /// How long the previous callback lasted, in nanoseconds.
    last_len_ns: i64,
}

impl GapDetector {
    pub fn new(rate: u32) -> Self {
        Self { rate: rate.max(1), expected_ns: None, last_len_ns: 0 }
    }

    fn duration_ns(&self, frames: usize) -> i64 {
        (frames as i64).saturating_mul(1_000_000_000) / self.rate as i64
    }

    /// Records a callback of `frames` frames whose first frame is heard at `playback_ns`. Returns
    /// true if a gap came before it: it is heard later than expected by more than half of the
    /// previous callback, and by at least [`MIN_GAP_NS`].
    pub fn check(&mut self, playback_ns: i64, frames: usize) -> bool {
        let threshold = (self.last_len_ns / 2).max(MIN_GAP_NS);
        let gap = self.expected_ns.is_some_and(|expected| playback_ns - expected > threshold);
        let start = match self.expected_ns {
            Some(expected) if !gap => expected + (playback_ns - expected) / FOLLOW,
            // The first callback, or the first after a gap: start again from where it is.
            _ => playback_ns,
        };
        self.last_len_ns = self.duration_ns(frames);
        self.expected_ns = Some(start + self.last_len_ns);
        gap
    }
}

/// Shorter lateness than this is never a gap, so that very short callbacks don't make the test
/// stricter than the timestamps are precise.
pub const MIN_GAP_NS: i64 = 1_000_000;
/// How quickly the expected time follows the timestamps: a sixteenth of the difference each time.
const FOLLOW: i64 = 16;

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    /// 480 frames at 48 kHz.
    const TEN_MS: i64 = 10_000_000;

    #[test]
    fn steady_callbacks_count_nothing() {
        let mut g = GapDetector::new(RATE);
        assert!((0..1_000).all(|i| !g.check(i * TEN_MS, 480)));
    }

    #[test]
    fn a_gap_counts_once() {
        let mut g = GapDetector::new(RATE);
        let mut t = 0;
        let mut gaps = 0;
        for i in 0..100 {
            if i == 50 {
                t += 3 * TEN_MS;
            }
            gaps += g.check(t, 480) as u32;
            t += TEN_MS;
        }
        assert_eq!(gaps, 1);
    }

    #[test]
    fn jitter_under_half_a_callback_counts_nothing() {
        let mut g = GapDetector::new(RATE);
        let jitter = [0, 4_000_000, -3_000_000, 4_500_000, -4_500_000, 1_000_000];
        assert!((0..600).all(|i| !g.check(i * TEN_MS + jitter[i as usize % jitter.len()], 480)));
    }

    #[test]
    fn callbacks_can_change_size() {
        let mut g = GapDetector::new(RATE);
        let mut t = 0;
        for frames in [480, 441, 1_000, 32, 480, 2_048] {
            assert!(!g.check(t, frames));
            t += frames as i64 * 1_000_000_000 / RATE as i64;
        }
        assert!(g.check(t + 3 * TEN_MS, 480), "after callbacks of every size, a gap still counts");
    }

    #[test]
    fn clock_drift_is_followed() {
        // The device runs 100 ppm slow against the system clock: 360 ms over an hour.
        let mut g = GapDetector::new(RATE);
        let gaps = (0..360_000i64).filter(|&i| g.check(i * (TEN_MS + 1_000), 480)).count();
        assert_eq!(gaps, 0);
    }

    #[test]
    fn a_gap_after_drift_still_counts() {
        let mut g = GapDetector::new(RATE);
        let mut t = 0;
        for _ in 0..10_000 {
            assert!(!g.check(t, 480));
            t += TEN_MS + 1_000;
        }
        assert!(g.check(t + 2 * TEN_MS, 480));
        assert!(!g.check(t + 3 * TEN_MS + 1_000, 480), "and it starts again from there");
    }

    #[test]
    fn the_first_callback_counts_nothing() {
        assert!(!GapDetector::new(RATE).check(123_456_789, 480));
    }
}
