//! Tracks stay together: an event written at the same position on any tracks, of any kind, starts on
//! the same sample, and that stays true through to the end of the song.

use std::sync::Arc;

use daw_dsp::{Renderer, compile};
use daw_model::registry::index;
use daw_model::time::TICKS_PER_BAR;
use daw_model::{DrumSound, Note, NoteId, Song, Tempo, Track, TrackId, TrackKind};

const BARS: u64 = 120;
/// A period the same size a live engine might use, and an odd one that shares nothing with the grid.
const PERIODS: [usize; 2] = [256, 379];

/// Tempos whose frames per tick aren't whole, where rounding errors would add up if any could.
const TEMPOS: [f64; 3] = [97.3, 133.33, 174.0];

/// A hit or note at the start of every bar, and one more on the song's very last tick of the last bar.
fn positions() -> Vec<u64> {
    let mut ticks: Vec<u64> = (0..BARS).map(|bar| bar * TICKS_PER_BAR).collect();
    // Off the beat too, where a tick lands between two frames.
    ticks.extend((0..BARS).map(|bar| bar * TICKS_PER_BAR + 1_447));
    ticks.push(BARS * TICKS_PER_BAR);
    ticks.sort_unstable();
    ticks
}

fn track(id: u32, kind: TrackKind, pitch: u8) -> Track {
    let mut t = Track::new(TrackId(id), format!("T{id}"), kind);
    t.notes = positions()
        .into_iter()
        .enumerate()
        .map(|(i, start)| Note { id: NoteId(i as u64 + 1), pitch, start, len: 60, strength: 0.8 })
        .collect();
    // Short enough to fall silent between events, so each start can be seen on its own.
    t.params.set(index::AMP_RELEASE, 0.001);
    t.params.set(index::KICK_LENGTH, 0.05);
    t.params.set(index::SNARE_LENGTH, 0.05);
    t.params.set(index::CLOSED_HAT_LENGTH, 0.01);
    t
}

fn tracks() -> Vec<Track> {
    vec![
        track(1, TrackKind::Instrument, 60),
        track(2, TrackKind::Drums, DrumSound::Kick.pitch()),
        track(3, TrackKind::Instrument, 79),
        track(4, TrackKind::Drums, DrumSound::Snare.pitch()),
        track(5, TrackKind::Drums, DrumSound::ClosedHat.pitch()),
    ]
}

fn song_of(tracks: Vec<Track>, bpm: f64) -> Song {
    Song { tempo: Tempo::from_bpm(bpm), tracks: tracks.into_iter().map(Arc::new).collect(), ..Song::default() }
}

fn render(song: &Song, rate: u32, period: usize, seconds_past_end: f64) -> Vec<f32> {
    let end = song.tempo.tick_to_frame(song.end_tick(), rate) as usize;
    let frames = end + (seconds_past_end * rate as f64) as usize;
    let mut renderer = Renderer::new(Arc::new(compile(song, rate)));
    renderer.play_from(0);
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    for (cl, cr) in l.chunks_mut(period).zip(r.chunks_mut(period)) {
        renderer.process(cl, cr);
    }
    l
}

/// The first frame of each burst of sound.
fn onsets(s: &[f32]) -> Vec<u64> {
    let mut found = Vec::new();
    let mut silent = true;
    let mut quiet_run = 0;
    for (frame, v) in s.iter().enumerate() {
        if *v != 0.0 {
            if silent {
                found.push(frame as u64);
            }
            silent = false;
            quiet_run = 0;
        } else {
            quiet_run += 1;
            // A waveform crosses zero all the time, so one zero sample doesn't end a sound.
            if quiet_run > 8 {
                silent = true;
            }
        }
    }
    found
}

#[test]
fn every_track_starts_every_event_on_the_same_sample_to_the_end_of_the_song() {
    for bpm in TEMPOS {
        for rate in [48_000, 44_100] {
            let tempo = Tempo::from_bpm(bpm);
            let expected: Vec<u64> = positions().into_iter().map(|t| tempo.tick_to_frame(t, rate)).collect();
            for track in tracks() {
                let name = track.name.clone();
                let out = render(&song_of(vec![track], bpm), rate, PERIODS[0], 0.5);
                let found = onsets(&out);
                assert_eq!(found, expected, "{name} at {bpm} BPM and {rate} Hz");
            }
        }
    }
}

/// Playing together changes nothing about when or how each track sounds.
#[test]
fn the_mix_is_exactly_its_tracks_added_up_at_any_buffer_size() {
    const TOLERANCE: f32 = 1e-5;
    for bpm in TEMPOS {
        let alone: Vec<Vec<f32>> = tracks()
            .into_iter()
            .map(|t| render(&song_of(vec![t], bpm), 48_000, PERIODS[0], 0.5))
            .collect();
        for period in PERIODS {
            let mix = render(&song_of(tracks(), bpm), 48_000, period, 0.5);
            assert!(alone.iter().all(|t| t.len() == mix.len()));
            for (frame, sample) in mix.iter().enumerate() {
                let sum: f32 = alone.iter().map(|t| t[frame]).sum();
                assert!(
                    (sample - sum).abs() <= TOLERANCE,
                    "{bpm} BPM, period {period}, frame {frame}: {sample} against {sum}"
                );
            }
        }
    }
}

/// The test above would pass on silence, so check it heard the end of the song.
#[test]
fn the_last_event_of_the_song_is_heard() {
    let tempo = Tempo::from_bpm(TEMPOS[0]);
    let last = tempo.tick_to_frame(BARS * TICKS_PER_BAR, 48_000) as usize;
    let out = render(&song_of(tracks(), TEMPOS[0]), 48_000, PERIODS[0], 0.5);
    assert_eq!(out[last - 1], 0.0, "silent just before");
    assert!(out[last] != 0.0 || out[last + 1] != 0.0, "and sounding at once");
}
