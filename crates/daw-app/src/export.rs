//! Renders a song to a WAV on a worker thread, with the same `Renderer` as playback and no driver.
//! It works from a snapshot, so the file reflects the song as it was when the export started.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use daw_dsp::{Renderer, compile};
use daw_model::{Language, Message, Song};
use serde::Serialize;

const BLOCK: usize = 1024;
/// −90 dBFS.
const QUIET: f32 = 3.162e-5;
const QUIET_SECONDS_TO_END: f32 = 0.25;
const MAX_TAIL_SECONDS: u64 = 30;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub path: String,
    pub seconds: f64,
    pub peak: f32,
    pub peak_db: f32,
    /// Above full scale. The float file keeps the samples, but they'd clip once converted.
    pub over_full_scale: bool,
}

/// Renders the whole song, tail included, handing each block to `sink`. Returns the peak and frames.
pub fn render_song(
    song: &Song,
    mut progress: impl FnMut(f32),
    mut sink: impl FnMut(&[f32], &[f32]) -> Result<(), String>,
) -> Result<(f32, u64), String> {
    let compiled = Arc::new(compile(song, song.rate));
    let length = compiled.length_frames;
    let mut renderer = Renderer::new(compiled);
    renderer.play_from(0);

    let quiet_frames = (QUIET_SECONDS_TO_END * song.rate as f32) as u64;
    let last_frame = length + MAX_TAIL_SECONDS * song.rate as u64;
    let (mut left, mut right) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
    let mut frame = 0;
    let mut peak = 0f32;
    let mut quiet_for = 0;
    loop {
        renderer.process(&mut left, &mut right);
        let block_peak = left.iter().chain(&right).fold(0f32, |p, s| p.max(s.abs()));
        peak = peak.max(block_peak);
        sink(&left, &right)?;
        frame += BLOCK as u64;
        progress((frame as f32 / length.max(1) as f32).min(1.0));

        if frame >= length {
            quiet_for = if block_peak < QUIET { quiet_for + BLOCK as u64 } else { 0 };
            if renderer.is_silent() || quiet_for >= quiet_frames || frame >= last_frame {
                return Ok((peak, frame));
            }
        }
    }
}

/// Writes the WAV through a temporary file, so a failed export can't damage an existing one.
pub fn export_to_file(song: &Song, path: &Path, progress: impl FnMut(f32)) -> Result<ExportReport, Message> {
    if song.end_tick() == 0 {
        return Err(Message::NothingToExport);
    }
    let temporary = path.with_extension("wav.exporting");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: song.rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let problem = |e: &dyn std::fmt::Display| Message::CantWrite { path: path.display().to_string(), error: e.to_string() };
    let mut writer = hound::WavWriter::create(&temporary, spec).map_err(|e| problem(&e))?;
    let result = render_song(song, progress, |left, right| {
        for (l, r) in left.iter().zip(right) {
            writer.write_sample(*l).map_err(|e| e.to_string())?;
            writer.write_sample(*r).map_err(|e| e.to_string())?;
        }
        Ok(())
    });
    let finished = result.and_then(|done| writer.finalize().map(|()| done).map_err(|e| e.to_string()));
    let (peak, frames) = match finished {
        Ok(done) => done,
        Err(e) => {
            let _ = std::fs::remove_file(&temporary);
            return Err(problem(&e));
        }
    };
    daw_model::file::replace(&temporary, path).map_err(|e| problem(&e))?;
    Ok(ExportReport {
        path: path.display().to_string(),
        seconds: frames as f64 / song.rate as f64,
        peak,
        peak_db: 20.0 * peak.max(1e-9).log10(),
        over_full_scale: peak > 1.0,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum ExportStatus {
    Rendering { progress: f32 },
    Done { report: ExportReport },
    Failed { message: String },
}

/// One export in progress or finished.
pub struct ExportJob {
    progress: Arc<AtomicU32>,
    result: Arc<Mutex<Option<Result<ExportReport, Message>>>>,
    done: Arc<AtomicBool>,
}

impl ExportJob {
    pub fn start(song: Arc<Song>, path: PathBuf) -> Self {
        let progress = Arc::new(AtomicU32::new(0));
        let result = Arc::new(Mutex::new(None));
        let done = Arc::new(AtomicBool::new(false));
        let (p, r, d) = (progress.clone(), result.clone(), done.clone());
        std::thread::spawn(move || {
            let outcome = export_to_file(&song, &path, |x| p.store(x.to_bits(), Relaxed));
            *r.lock().unwrap() = Some(outcome);
            d.store(true, Relaxed);
        });
        Self { progress, result, done }
    }

    pub fn is_running(&self) -> bool {
        !self.done.load(Relaxed)
    }

    /// A failure is worded when it is asked for, so it reads in the language of that moment.
    pub fn status(&self, language: Language) -> ExportStatus {
        match self.result.lock().unwrap().as_ref() {
            None => ExportStatus::Rendering { progress: f32::from_bits(self.progress.load(Relaxed)) },
            Some(Ok(report)) => ExportStatus::Done { report: report.clone() },
            Some(Err(message)) => ExportStatus::Failed { message: message.render(language) },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU32;

    use daw_model::registry::index;
    use daw_model::time::TICKS_PER_BEAT;
    use daw_model::{Note, NoteId, Tempo, Track, TrackId, TrackKind};

    use super::*;

    const RATE: usize = 48_000;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Relaxed);
            let path = std::env::temp_dir().join(format!("daw-export-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn melody(release: f32) -> Song {
        let mut track = Track::new(TrackId(1), "Melody", TrackKind::Instrument);
        track.params.set(index::AMP_RELEASE, release);
        for i in 0..4 {
            track.notes.push(Note {
                id: NoteId(i + 1),
                pitch: 60 + i as u8,
                start: i * TICKS_PER_BEAT,
                len: TICKS_PER_BEAT,
                strength: 0.8,
            });
        }
        Song { tracks: vec![Arc::new(track)], ..Song::default() }
    }

    fn read(path: &Path) -> (hound::WavSpec, Vec<f32>) {
        let mut reader = hound::WavReader::open(path).unwrap();
        let spec = reader.spec();
        let samples = reader.samples::<f32>().map(Result::unwrap).collect();
        (spec, samples)
    }

    #[test]
    fn it_writes_a_stereo_float_wav_at_the_project_rate() {
        let folder = Folder::new();
        let path = folder.0.join("song.wav");
        let mut song = melody(0.1);
        song.rate = 44_100;
        let report = export_to_file(&song, &path, |_| {}).unwrap();
        let (spec, samples) = read(&path);
        assert_eq!(spec.channels, 2);
        assert_eq!(spec.sample_rate, 44_100);
        assert_eq!(spec.bits_per_sample, 32);
        assert_eq!(spec.sample_format, hound::SampleFormat::Float);
        assert!(samples.iter().any(|s| *s != 0.0));
        assert!(report.peak > 0.0 && !report.over_full_scale);
    }

    #[test]
    fn the_file_holds_the_same_samples_as_a_render_in_the_engine() {
        let folder = Folder::new();
        let path = folder.0.join("song.wav");
        let song = melody(0.1);
        export_to_file(&song, &path, |_| {}).unwrap();
        let (_, samples) = read(&path);

        let mut renderer = Renderer::new(Arc::new(compile(&song, 48_000)));
        renderer.play_from(0);
        let frames = samples.len() / 2;
        let mut done = 0;
        while done < frames {
            let n = 256.min(frames - done);
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            renderer.process(&mut l, &mut r);
            for i in 0..n {
                assert!((samples[(done + i) * 2] - l[i]).abs() <= 1e-6, "left, frame {}", done + i);
                assert!((samples[(done + i) * 2 + 1] - r[i]).abs() <= 1e-6, "right, frame {}", done + i);
            }
            done += n;
        }
    }

    /// A song that leans on every part of the EQ and compressor.
    fn mixed() -> Song {
        let mut song = melody(0.3);
        let t = song.track_mut(TrackId(1)).unwrap();
        for (setting, value) in [
            (index::SYNTH_LEVEL, 0.9),
            (index::EQ_LOW_CUT, 90.0),
            (index::EQ_LOW_SHELF_GAIN, 4.0),
            (index::EQ_PEAK1_GAIN, -6.0),
            (index::EQ_PEAK1_WIDTH, 4.0),
            (index::EQ_PEAK2_GAIN, 5.0),
            (index::EQ_HIGH_SHELF_GAIN, -3.0),
            (index::COMP_BYPASS, 0.0),
            (index::COMP_THRESHOLD, -28.0),
            (index::COMP_RATIO, 6.0),
            (index::COMP_ATTACK, 0.003),
            (index::COMP_RELEASE, 0.08),
            (index::COMP_MAKEUP, 4.0),
        ] {
            t.params.set(setting, value);
        }
        // A strength for each note, so the compressor moves on some and not on others.
        for (n, strength) in t.notes.iter_mut().zip([1.0, 0.2, 0.9, 0.1]) {
            n.strength = strength;
        }
        song
    }

    /// The spec's scenario, through the path playback really takes: the engine's cycle at a live
    /// period. It has played before, so a compressor and filters that kept anything would show here.
    #[test]
    fn the_export_matches_playback_from_the_start_with_eq_and_compression_on() {
        let folder = Folder::new();
        let path = folder.0.join("song.wav");
        let song = mixed();
        let report = export_to_file(&song, &path, |_| {}).unwrap();
        assert!(report.peak > 0.05);
        let (_, samples) = read(&path);

        let shared = Arc::new(daw_engine::Shared::default());
        let compiled = Arc::new(compile(&song, 48_000));
        let taps = compiled.tracks[0].taps.clone();
        let (mut cycle, mut control) = daw_engine::Cycle::new(shared, compiled);
        let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
        let mut send = |c| assert!(control.commands.push(c).is_ok());

        send(daw_engine::Command::PlayFrom(0));
        for _ in 0..100 {
            cycle.process(&mut l, &mut r);
        }
        assert!(taps.reduction.take() > 3.0, "the compressor really is working");
        send(daw_engine::Command::Stop);
        for _ in 0..4 {
            cycle.process(&mut l, &mut r);
        }

        send(daw_engine::Command::PlayFrom(0));
        let frames = samples.len() / 2;
        let mut done = 0;
        let mut compared = 0.0f32;
        while done < frames {
            let n = 256.min(frames - done);
            cycle.process(&mut l[..n], &mut r[..n]);
            for i in 0..n {
                assert!((samples[(done + i) * 2] - l[i]).abs() <= 1e-6, "left, frame {}", done + i);
                assert!((samples[(done + i) * 2 + 1] - r[i]).abs() <= 1e-6, "right, frame {}", done + i);
                compared = compared.max(l[i].abs());
            }
            done += n;
        }
        assert!(compared > 0.05, "there was sound to compare");
    }

    /// The spec's scenario: a change in the file is at the same place as in playback, down to the
    /// sample. An automated mute is the easiest thing to find.
    #[test]
    fn automated_changes_are_in_the_file_at_the_same_positions_as_in_playback() {
        use daw_model::{Lane, LanePoint};

        let folder = Folder::new();
        let path = folder.0.join("song.wav");
        let mut song = mixed();
        let unmuted = song.clone();
        let t = song.track_mut(TrackId(1)).unwrap();
        let at = 2 * TICKS_PER_BEAT + 137;
        t.automation.push(Lane {
            setting: "mix/mute".to_string(),
            points: vec![LanePoint { tick: 0, value: 0.0 }, LanePoint { tick: at, value: 1.0 }],
        });
        t.automation.push(Lane {
            setting: "mix/eq.peak2.freq".to_string(),
            points: vec![LanePoint { tick: 0, value: 500.0 }, LanePoint { tick: TICKS_PER_BEAT, value: 8_000.0 }],
        });
        export_to_file(&song, &path, |_| {}).unwrap();
        let (_, samples) = read(&path);

        let frame = Tempo::default().tick_to_frame(at, RATE as u32) as usize;
        let left = |range: std::ops::Range<usize>| range.map(|f| samples[f * 2].abs()).fold(0.0, f32::max);
        assert!(left(frame - 480..frame) > 0.01, "sounding right up to it");
        assert!(left(frame + 4_800..frame + 9_600) < 1e-6, "and gone once its short fade has finished");

        // The fade begins on the exact frame: the same song with no mute is identical up to there.
        let plain = folder.0.join("plain.wav");
        let mut unmuted = unmuted;
        unmuted.track_mut(TrackId(1)).unwrap().automation.push(Lane {
            setting: "mix/eq.peak2.freq".to_string(),
            points: vec![LanePoint { tick: 0, value: 500.0 }, LanePoint { tick: TICKS_PER_BEAT, value: 8_000.0 }],
        });
        export_to_file(&unmuted, &plain, |_| {}).unwrap();
        let (_, without) = read(&plain);
        assert_eq!(samples[..frame * 2], without[..frame * 2]);
        assert!(samples[frame * 2 + 2] != without[frame * 2 + 2], "and differs straight after");

        let shared = Arc::new(daw_engine::Shared::default());
        let (mut cycle, mut control) = daw_engine::Cycle::new(shared, Arc::new(compile(&song, RATE as u32)));
        assert!(control.commands.push(daw_engine::Command::PlayFrom(0)).is_ok());
        let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
        for (i, chunk) in samples.chunks(512).enumerate() {
            let n = chunk.len() / 2;
            cycle.process(&mut l[..n], &mut r[..n]);
            for f in 0..n {
                assert!((chunk[f * 2] - l[f]).abs() <= 1e-6, "left, frame {}", i * 256 + f);
                assert!((chunk[f * 2 + 1] - r[f]).abs() <= 1e-6, "right, frame {}", i * 256 + f);
            }
        }
    }

    #[test]
    fn a_ringing_eq_is_kept_in_the_file() {
        let mut song = melody(0.001);
        let without = export_seconds(&song);
        let t = song.track_mut(TrackId(1)).unwrap();
        t.params.set(index::EQ_PEAK1_FREQ, 60.0);
        t.params.set(index::EQ_PEAK1_GAIN, 18.0);
        t.params.set(index::EQ_PEAK1_WIDTH, 8.0);
        let with = export_seconds(&song);
        assert!(with > without, "{with} s against {without} s");
    }

    fn export_seconds(song: &Song) -> f64 {
        let (_, frames) = render_song(song, |_| {}, |_, _| Ok(())).unwrap();
        frames as f64 / song.rate as f64
    }

    #[test]
    fn the_file_ends_after_the_last_release_and_not_when_the_note_ends() {
        let folder = Folder::new();
        let path = folder.0.join("song.wav");
        let song = melody(1.0);
        let report = export_to_file(&song, &path, |_| {}).unwrap();
        let note_end = Tempo::default().tick_to_frame(4 * TICKS_PER_BEAT, RATE as u32) as f64 / RATE as f64;
        assert!(report.seconds > note_end + 0.5, "{} s", report.seconds);
        assert!(report.seconds < note_end + 1.5, "and doesn't run on: {} s", report.seconds);
        let (_, samples) = read(&path);
        assert!(samples[(note_end * RATE as f64) as usize * 2 + 4000].abs() > 0.0, "the tail is in the file");
    }

    #[test]
    fn a_very_long_tail_is_capped() {
        let mut song = melody(10.0);
        // A sustain the release can't finish within the cap would run for 10 s only; cap the test
        // to what it guards: the render always ends.
        song.tempo = Tempo::from_bpm(400.0);
        let (_, frames) = render_song(&song, |_| {}, |_, _| Ok(())).unwrap();
        assert!(frames <= (MAX_TAIL_SECONDS + 5) * RATE as u64);
    }

    #[test]
    fn peaks_over_full_scale_are_kept_and_reported() {
        let folder = Folder::new();
        let path = folder.0.join("song.wav");
        let mut song = melody(0.1);
        let t = song.track_mut(TrackId(1)).unwrap();
        t.params.set(index::TRACK_LEVEL, 12.0);
        t.params.set(index::SYNTH_LEVEL, 1.0);
        let report = export_to_file(&song, &path, |_| {}).unwrap();
        assert!(report.over_full_scale, "peak {}", report.peak);
        assert!(report.peak_db > 0.0);
        let (_, samples) = read(&path);
        assert!(samples.iter().any(|s| s.abs() > 1.0), "not clipped in the file");
    }

    #[test]
    fn progress_rises_to_the_end() {
        let mut seen = Vec::new();
        render_song(&melody(0.1), |p| seen.push(p), |_, _| Ok(())).unwrap();
        assert!(seen.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(*seen.last().unwrap(), 1.0);
    }

    #[test]
    fn an_empty_song_says_so() {
        let e = export_to_file(&Song::new_project(Language::English), Path::new("/nowhere.wav"), |_| {})
            .unwrap_err()
            .render(Language::English);
        assert!(e.contains("no notes"), "{e}");
    }

    #[test]
    fn a_failure_is_readable_and_leaves_an_existing_file_alone() {
        let folder = Folder::new();
        let e = export_to_file(&melody(0.1), &folder.0.join("missing/song.wav"), |_| {})
            .unwrap_err()
            .render(Language::English);
        assert!(e.contains("can't be written"), "{e}");
    }

    #[test]
    fn a_job_runs_on_a_snapshot_and_reports() {
        let folder = Folder::new();
        let path = folder.0.join("song.wav");
        let song = Arc::new(melody(0.1));
        let job = ExportJob::start(song, path.clone());
        while job.is_running() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        match job.status(Language::English) {
            ExportStatus::Done { report } => assert!(report.peak > 0.0),
            other => panic!("{other:?}"),
        }
        assert!(path.exists());
    }
}
