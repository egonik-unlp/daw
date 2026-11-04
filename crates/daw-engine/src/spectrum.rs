//! The live spectrum: a thread away from the audio path that reads a track's recent sound about 30
//! times a second and turns it into levels the interface can draw. It only runs an analysis when a
//! track is being watched, and it can't affect the audio: the audio thread never waits for it.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use daw_dsp::TAP_FRAMES;
use daw_dsp::TrackTaps;
use daw_dsp::eq::shown_frequency;
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

const EVERY: Duration = Duration::from_millis(33);
/// How many levels the picture gets, evenly across it.
pub const SPECTRUM_BANDS: usize = 96;
/// What silence reads as. Anything quieter is drawn the same.
pub const FLOOR_DB: f32 = -100.0;
/// How far a band's level can fall between two analyses, so the picture is readable.
const FALL_DB: f32 = 2.0;

/// Turns samples into band levels. Keeps its working memory, so it doesn't allocate each time.
pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    buffer: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    /// The range of FFT bins, as fractions, that each band covers.
    edges: Vec<(f32, f32)>,
}

impl Analyzer {
    pub fn new(rate: u32) -> Self {
        let fft = FftPlanner::new().plan_fft_forward(TAP_FRAMES);
        let scratch = vec![Complex::default(); fft.get_inplace_scratch_len()];
        let n = TAP_FRAMES as f32;
        let window = (0..TAP_FRAMES)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos())
            .collect();
        let bin_of = |frequency: f32| frequency * n / rate as f32;
        let position = |band: f32| band / SPECTRUM_BANDS as f32;
        let edges = (0..SPECTRUM_BANDS)
            .map(|b| (bin_of(shown_frequency(position(b as f32))), bin_of(shown_frequency(position(b as f32 + 1.0)))))
            .collect();
        Self { fft, window, buffer: vec![Complex::default(); TAP_FRAMES], scratch, edges }
    }

    /// The level of each band in dB, where a full-scale tone reads 0. `samples` is one tap's length.
    pub fn analyze(&mut self, samples: &[f32], out: &mut [f32]) {
        for ((slot, sample), window) in self.buffer.iter_mut().zip(samples).zip(&self.window) {
            *slot = Complex::new(sample * window, 0.0);
        }
        self.fft.process_with_scratch(&mut self.buffer, &mut self.scratch);
        // A Hann window halves a tone's height, and a real tone splits between two sides.
        let scale = 4.0 / TAP_FRAMES as f32;
        let level_at = |bin: usize| self.buffer[bin.min(TAP_FRAMES / 2)].norm() * scale;
        for (band, &(low, high)) in out.iter_mut().zip(&self.edges) {
            let (first, last) = (low.round() as usize, high.round() as usize);
            // Low bands can be narrower than one bin, so they read the nearest one. A band above
            // half the sample rate has nothing in it.
            let level = if low >= (TAP_FRAMES / 2) as f32 {
                0.0
            } else {
                (first..=last.max(first)).map(level_at).fold(0.0, f32::max)
            };
            *band = (20.0 * level.max(1e-9).log10()).max(FLOOR_DB);
        }
    }
}

struct Watching {
    taps: Mutex<Option<Arc<TrackTaps>>>,
    latest: Mutex<Vec<f32>>,
    quit: AtomicBool,
}

pub struct SpectrumThread {
    state: Arc<Watching>,
}

impl SpectrumThread {
    pub fn start(rate: u32) -> Self {
        let state = Arc::new(Watching {
            taps: Mutex::new(None),
            latest: Mutex::new(Vec::new()),
            quit: AtomicBool::new(false),
        });
        let shared = state.clone();
        std::thread::spawn(move || {
            let mut analyzer = Analyzer::new(rate);
            let mut samples = vec![0.0; TAP_FRAMES];
            let mut levels = vec![FLOOR_DB; SPECTRUM_BANDS];
            let mut shown = vec![FLOOR_DB; SPECTRUM_BANDS];
            while !shared.quit.load(Relaxed) {
                std::thread::sleep(EVERY);
                let taps = shared.taps.lock().unwrap().clone();
                let Some(taps) = taps else { continue };
                taps.audio.latest(&mut samples);
                analyzer.analyze(&samples, &mut levels);
                for (s, l) in shown.iter_mut().zip(&levels) {
                    *s = l.max(*s - FALL_DB);
                }
                // A new track may have been chosen meanwhile, and its picture mustn't start with this.
                if shared.taps.lock().unwrap().as_ref().is_some_and(|now| Arc::ptr_eq(now, &taps)) {
                    shared.latest.lock().unwrap().clone_from(&shown);
                } else {
                    shown.fill(FLOOR_DB);
                }
            }
        });
        Self { state }
    }

    pub fn watch(&self, taps: Option<Arc<TrackTaps>>) {
        let mut held = self.state.taps.lock().unwrap();
        let same = match (held.as_ref(), taps.as_ref()) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.state.latest.lock().unwrap().clear();
        }
        *held = taps;
    }

    pub fn latest(&self) -> Vec<f32> {
        self.state.latest.lock().unwrap().clone()
    }
}

impl Drop for SpectrumThread {
    fn drop(&mut self) {
        self.state.quit.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use daw_dsp::{Renderer, compile};
    use daw_model::registry::index;
    use daw_model::time::TICKS_PER_BAR;
    use daw_model::{Note, NoteId, Song, Track, TrackId, TrackKind};

    use super::*;

    const RATE: u32 = 48_000;

    fn band_of(frequency: f32) -> usize {
        let position = (frequency / 20.0).ln() / 1000f32.ln();
        (position * SPECTRUM_BANDS as f32) as usize
    }

    fn levels_of(samples: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0; SPECTRUM_BANDS];
        Analyzer::new(RATE).analyze(samples, &mut out);
        out
    }

    #[test]
    fn a_full_scale_tone_reads_zero_in_its_own_band() {
        let tone: Vec<f32> =
            (0..TAP_FRAMES).map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE as f32).sin()).collect();
        let levels = levels_of(&tone);
        let at = band_of(1_000.0);
        assert!(levels[at - 1..=at + 1].iter().any(|l| l.abs() < 1.0), "{:?}", &levels[at - 1..=at + 1]);
        assert!(levels[band_of(5_000.0)] < -40.0, "and much less elsewhere");
    }

    #[test]
    fn silence_reads_as_the_floor_everywhere() {
        assert!(levels_of(&vec![0.0; TAP_FRAMES]).iter().all(|l| *l == FLOOR_DB));
    }

    #[test]
    fn a_band_above_what_the_rate_can_hold_is_empty() {
        let tone: Vec<f32> = (0..TAP_FRAMES).map(|i| (i as f32 * 0.5).sin()).collect();
        let mut out = vec![0.0; SPECTRUM_BANDS];
        Analyzer::new(22_050).analyze(&tone, &mut out);
        assert_eq!(out[SPECTRUM_BANDS - 1], FLOOR_DB);
    }

    /// A note with a lot of energy low down: note 28 is about 41 Hz, with many harmonics above it.
    fn low_track(low_cut: Option<f32>, bypass: bool) -> Song {
        let mut track = Track::new(TrackId(1), "Bass", TrackKind::Instrument);
        track.notes.push(Note { id: NoteId(1), pitch: 28, start: 0, len: TICKS_PER_BAR * 8, strength: 0.9 });
        if let Some(frequency) = low_cut {
            track.params.set(index::EQ_LOW_CUT, frequency);
        }
        track.params.set(index::EQ_BYPASS, if bypass { 1.0 } else { 0.0 });
        Song { tracks: vec![Arc::new(track)], ..Song::default() }
    }

    /// The whole path the panel reads: a song through the renderer, the track's tap, and the analysis.
    fn spectrum_of(song: &Song) -> Vec<f32> {
        let compiled = Arc::new(compile(song, RATE));
        let taps = compiled.tracks[0].taps.clone();
        let mut renderer = Renderer::new(compiled);
        renderer.play_from(0);
        let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
        for _ in 0..(RATE as usize / 256) {
            renderer.process(&mut l, &mut r);
        }
        let mut samples = vec![0.0; TAP_FRAMES];
        taps.audio.latest(&mut samples);
        levels_of(&samples)
    }

    /// The spec's scenario: lowering the curve below 100 Hz shows less energy there.
    #[test]
    fn cutting_low_frequencies_shows_in_the_spectrum() {
        let open = spectrum_of(&low_track(None, false));
        let cut = spectrum_of(&low_track(Some(150.0), false));
        let at = band_of(41.2);
        let strongest = |s: &[f32]| s[at - 2..=at + 2].iter().copied().fold(FLOOR_DB, f32::max);
        assert!(strongest(&cut) < strongest(&open) - 15.0, "{} against {}", strongest(&cut), strongest(&open));
        let high = band_of(3_000.0);
        let strong_high = |s: &[f32]| s[high - 3..=high + 3].iter().copied().fold(FLOOR_DB, f32::max);
        assert!((strong_high(&cut) - strong_high(&open)).abs() < 1.5, "and not higher up");
    }

    #[test]
    fn a_bypassed_eq_shows_the_sound_as_it_was() {
        let open = spectrum_of(&low_track(None, false));
        let bypassed = spectrum_of(&low_track(Some(150.0), true));
        for (a, b) in open.iter().zip(&bypassed) {
            assert!((a - b).abs() < 0.01, "{a} against {b}");
        }
    }

    #[test]
    fn the_thread_publishes_for_a_watched_track_and_stops_when_it_isnt() {
        let thread = SpectrumThread::start(RATE);
        assert!(thread.latest().is_empty());
        let taps = Arc::new(TrackTaps::default());
        let tone: Vec<f32> = (0..TAP_FRAMES).map(|i| (i as f32 * 0.1).sin()).collect();
        taps.audio.push(&tone, &tone);
        thread.watch(Some(taps.clone()));
        let begun = std::time::Instant::now();
        while thread.latest().is_empty() {
            assert!(begun.elapsed() < Duration::from_secs(5), "nothing was published");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(thread.latest().len(), SPECTRUM_BANDS);
        assert!(thread.latest().iter().any(|l| *l > -20.0));
        thread.watch(None);
        assert!(thread.latest().is_empty(), "and doesn't keep showing it");
    }
}
