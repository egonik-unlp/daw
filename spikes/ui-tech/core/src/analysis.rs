//! Turns a run's logs into the numbers design.md gates on.

use crate::code_of_midi;
use crate::keyboard::Press;

pub const KEY_LIMIT_MS: f64 = 30.0;
pub const KEY_REQUIRED_PRESSES: usize = 200;
/// 55 fps as a frame interval.
pub const FRAME_LIMIT_MS: f64 = 1000.0 / 55.0;
/// A note this long after any press of its key didn't come from that press.
const MAX_PLAUSIBLE_MS: f64 = 250.0;

#[derive(Debug, Clone, Copy)]
pub struct Rendered {
    pub midi: u8,
    pub t_rust_ns: i64,
    pub t_callback_ns: i64,
    pub latency_frames: u32,
    pub buffer: u32,
}

/// One press matched to its note, split by where the time went.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Latency {
    /// Kernel timestamp to the UI's call into Rust: the path being compared.
    pub ui_ms: f64,
    /// That call to the start of the period that renders the note.
    pub wait_ms: f64,
    /// Reported output latency of the port.
    pub output_ms: f64,
}

impl Latency {
    pub fn total_ms(&self) -> f64 {
        self.ui_ms + self.wait_ms + self.output_ms
    }
}

#[derive(Debug, Default)]
pub struct Matched {
    pub latencies: Vec<Latency>,
    /// Notes that had no recent press of their key.
    pub unmatched_notes: usize,
    /// Presses that no note answered.
    pub unanswered_presses: usize,
}

/// Each note belongs to the latest press of its key before the note reached Rust, and a press
/// answers one note at most.
pub fn match_presses(presses: &[Press], rendered: &[Rendered], rate: u32) -> Matched {
    let mut used = vec![false; presses.len()];
    let mut out = Matched::default();
    for r in rendered {
        let code = code_of_midi(r.midi);
        let found = presses
            .iter()
            .enumerate()
            .rev()
            .find(|(_, p)| Some(p.code) == code && p.t_ns <= r.t_rust_ns);
        match found {
            Some((i, p))
                if !used[i] && (r.t_rust_ns - p.t_ns) as f64 / 1e6 < MAX_PLAUSIBLE_MS =>
            {
                used[i] = true;
                out.latencies.push(Latency {
                    ui_ms: (r.t_rust_ns - p.t_ns) as f64 / 1e6,
                    wait_ms: (r.t_callback_ns - r.t_rust_ns) as f64 / 1e6,
                    output_ms: r.latency_frames as f64 * 1000.0 / rate as f64,
                });
            }
            _ => out.unmatched_notes += 1,
        }
    }
    out.unanswered_presses = used.iter().filter(|u| !**u).count();
    out
}

/// Nearest-rank percentile; `p` in 0–100. `None` for an empty list.
pub fn percentile(values: &[f64], p: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = ((p / 100.0 * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    Some(sorted[rank - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: i64 = 1_000_000;

    fn press(t_ms: i64, code: u16) -> Press {
        Press { t_ns: t_ms * MS, code }
    }

    fn note(rust_ms: i64, callback_ms: i64, midi: u8) -> Rendered {
        Rendered {
            midi,
            t_rust_ns: rust_ms * MS,
            t_callback_ns: callback_ms * MS,
            latency_frames: 480,
            buffer: 256,
        }
    }

    #[test]
    fn splits_the_time_and_adds_the_reported_latency() {
        let m = match_presses(&[press(100, 30)], &[note(110, 114, 60)], 48_000);
        assert_eq!(
            m.latencies,
            vec![Latency { ui_ms: 10.0, wait_ms: 4.0, output_ms: 10.0 }]
        );
        assert_eq!(m.latencies[0].total_ms(), 24.0);
        assert_eq!((m.unmatched_notes, m.unanswered_presses), (0, 0));
    }

    #[test]
    fn matches_by_key_when_presses_overlap() {
        let presses = [press(100, 30), press(101, 31)];
        let notes = [note(112, 113, 62), note(113, 114, 60)];
        let m = match_presses(&presses, &notes, 48_000);
        assert_eq!(m.latencies[0].ui_ms, 11.0, "S: pressed at 101, arrived at 112");
        assert_eq!(m.latencies[1].ui_ms, 13.0, "A: pressed at 100, arrived at 113");
    }

    #[test]
    fn reports_notes_and_presses_that_do_not_pair_up() {
        let presses = [press(100, 30), press(1000, 30)];
        let notes = [note(110, 111, 60), note(700, 701, 60), note(112, 113, 62)];
        let m = match_presses(&presses, &notes, 48_000);
        assert_eq!(m.latencies.len(), 1);
        assert_eq!(m.unmatched_notes, 2, "too late, and a key never pressed");
        assert_eq!(m.unanswered_presses, 1);
    }

    #[test]
    fn a_press_answers_one_note_only() {
        let m = match_presses(&[press(100, 30)], &[note(110, 111, 60), note(120, 121, 60)], 48_000);
        assert_eq!(m.latencies.len(), 1);
        assert_eq!(m.unmatched_notes, 1);
    }

    #[test]
    fn percentile_uses_nearest_rank() {
        let values: Vec<f64> = (1..=200).map(f64::from).collect();
        assert_eq!(percentile(&values, 95.0), Some(190.0));
        assert_eq!(percentile(&values, 100.0), Some(200.0));
        assert_eq!(percentile(&[], 95.0), None);
    }
}
