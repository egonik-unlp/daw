//! The central engine rule: rendering doesn't depend on how the buffers fall. This stays in the
//! suite and grows with each processor added, by giving `random_song` more of the song to vary.

use std::sync::Arc;

use daw_dsp::{Renderer, compile};
use daw_model::registry::{PARAMS, ParamKind};
use daw_model::time::TICKS_PER_BEAT;
use daw_model::registry::index;
use daw_model::{DrumSound, Lane, LanePoint, Note, NoteId, Song, Tempo, Track, TrackId, TrackKind};

const TOLERANCE: f32 = 1e-6;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Every registered setting gets a random value, so nothing escapes the rule by staying at default.
fn random_track(rng: &mut Rng, id: u32, length: u64) -> Track {
    let kind = if rng.below(2) == 0 { TrackKind::Instrument } else { TrackKind::Drums };
    let mut track = Track::new(TrackId(id), format!("Track {id}"), kind);
    for (i, def) in PARAMS.iter().enumerate() {
        track.params.set(i, def.denormalize(rng.unit()));
        if matches!(def.kind, ParamKind::Stepped { .. }) {
            assert_eq!(track.params.get(i).fract(), 0.0);
        }
    }
    // Long tails would make the test slow without adding coverage.
    let mut tick = rng.below(TICKS_PER_BEAT);
    let mut note = 1;
    while tick < length {
        track.notes.push(Note {
            id: NoteId(note),
            pitch: match kind {
                TrackKind::Instrument => 24 + rng.below(90) as u8,
                TrackKind::Drums => DrumSound::ALL[rng.below(4) as usize].pitch(),
            },
            start: tick,
            len: 1 + rng.below(TICKS_PER_BEAT * 2),
            strength: rng.unit(),
        });
        note += 1;
        tick += rng.below(TICKS_PER_BEAT / 2);
    }
    // A few settings on the move, smooth and stepped, with points anywhere. Mute and solo stay out:
    // the first track is kept audible below so that this test has something to compare.
    for _ in 0..4 {
        let setting = rng.below(PARAMS.len() as u64) as usize;
        let def = &PARAMS[setting];
        if setting == index::TRACK_MUTE || setting == index::TRACK_SOLO || track.lane(def.id).is_some() {
            continue;
        }
        let mut lane = Lane { setting: def.id.to_string(), points: Vec::new() };
        let mut at = rng.below(TICKS_PER_BEAT);
        for _ in 0..6 {
            lane.points.push(LanePoint { tick: at, value: def.denormalize(rng.unit()) });
            at += 1 + rng.below(TICKS_PER_BEAT);
        }
        track.automation.push(lane);
    }
    track
}

fn random_song(seed: u64) -> Song {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let tracks = 1 + rng.below(4) as u32;
    let length = TICKS_PER_BEAT * 8;
    Song {
        tempo: Tempo::from_bpm(60.0 + rng.unit() as f64 * 120.0),
        tracks: (0..tracks)
            .map(|id| {
                let mut track = random_track(&mut rng, id, length);
                // Random mutes and solos could silence a whole song, which would test nothing.
                if id == 0 {
                    track.params.set(index::TRACK_MUTE, 0.0);
                    track.params.set(index::TRACK_SOLO, 1.0);
                    track.params.set(index::TRACK_LEVEL, 0.0);
                    // Bypass is random elsewhere: this keeps every song going through both.
                    track.params.set(index::EQ_BYPASS, 0.0);
                    track.params.set(index::COMP_BYPASS, 0.0);
                }
                Arc::new(track)
            })
            .collect(),
        ..Song::default()
    }
}

fn render(song: &Song, rate: u32, frames: usize, mut next_size: impl FnMut() -> usize) -> (Vec<f32>, Vec<f32>) {
    let mut renderer = Renderer::new(Arc::new(compile(song, rate)));
    renderer.play_from(0);
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    let mut done = 0;
    while done < frames {
        let end = (done + next_size()).min(frames);
        renderer.process(&mut left[done..end], &mut right[done..end]);
        done = end;
    }
    (left, right)
}

fn assert_same(a: &[f32], b: &[f32], what: &str) {
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert!((x - y).abs() <= TOLERANCE, "{what}: frame {i}: {x} against {y}");
    }
}

#[test]
fn buffer_size_makes_no_difference() {
    for rate in [48_000, 44_100] {
        for seed in 1..=12 {
            let song = random_song(seed);
            let frames = rate as usize * 5;

            let (l64, r64) = render(&song, rate, frames, || 64);
            assert!(l64.iter().any(|s| *s != 0.0), "seed {seed} produced no sound");
            assert!(l64.iter().all(|s| s.is_finite()), "seed {seed} went non-finite");

            let (l1024, r1024) = render(&song, rate, frames, || 1024);
            assert_same(&l64, &l1024, &format!("seed {seed}, left, 1024"));
            assert_same(&r64, &r1024, &format!("seed {seed}, right, 1024"));

            let mut rng = Rng(seed | 1 << 32);
            let (lr, rr) = render(&song, rate, frames, || 1 + rng.below(2048) as usize);
            assert_same(&l64, &lr, &format!("seed {seed}, left, random"));
            assert_same(&r64, &rr, &format!("seed {seed}, right, random"));
        }
    }
}

#[test]
fn single_frame_buffers_make_no_difference() {
    let song = random_song(99);
    let frames = 48_000;
    let (l, r) = render(&song, 48_000, frames, || 256);
    let (l1, r1) = render(&song, 48_000, frames, || 1);
    assert_same(&l, &l1, "left");
    assert_same(&r, &r1, "right");
}

/// The song's own randomness has to come from the song, not from what ran before it.
#[test]
fn rendering_twice_gives_the_same_result() {
    let song = random_song(7);
    let a = render(&song, 48_000, 96_000, || 512);
    let b = render(&song, 48_000, 96_000, || 512);
    assert_same(&a.0, &b.0, "left");
    assert_same(&a.1, &b.1, "right");
}

/// A setting moved while playing, including bypasses, has to fall the same way too. Commands land on
/// the first frame of whichever buffer holds them, so the changes come at frames all sizes share.
#[test]
fn moving_eq_and_compressor_settings_while_playing_makes_no_difference() {
    const CHANGE_EVERY: usize = 4_096;
    let moves = [
        (index::EQ_BYPASS, 1.0),
        (index::EQ_LOW_CUT, 500.0),
        (index::COMP_BYPASS, 1.0),
        (index::EQ_BYPASS, 0.0),
        (index::COMP_BYPASS, 0.0),
        (index::EQ_PEAK1_GAIN, -18.0),
        (index::COMP_THRESHOLD, -50.0),
        (index::COMP_MAKEUP, 12.0),
        (index::EQ_HIGH_SHELF_GAIN, 18.0),
    ];
    let mut track = Track::new(TrackId(0), "Moving", TrackKind::Instrument);
    track.params.set(index::COMP_BYPASS, 0.0);
    track.params.set(index::SYNTH_LEVEL, 0.8);
    track.notes = (0..16)
        .map(|i| Note { id: NoteId(i + 1), pitch: 40 + i as u8, start: i * TICKS_PER_BEAT / 2, len: TICKS_PER_BEAT / 3, strength: 0.2 + i as f32 * 0.05 })
        .collect();
    let song = Song { tracks: vec![Arc::new(track)], ..Song::default() };
    let run = |sizes: &[usize]| {
        let mut renderer = Renderer::new(Arc::new(compile(&song, 48_000)));
        renderer.play_from(0);
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for &(setting, value) in &moves {
            renderer.set_param(TrackId(0), setting, value);
            let mut done = 0;
            let mut next = sizes.iter().cycle();
            while done < CHANGE_EVERY {
                let n = (*next.next().unwrap()).min(CHANGE_EVERY - done);
                let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
                renderer.process(&mut l, &mut r);
                left.extend(l);
                right.extend(r);
                done += n;
            }
        }
        (left, right)
    };
    let (a, b) = (run(&[64]), run(&[1, 7, 256, 1023]));
    assert!(a.0.iter().any(|s| *s != 0.0));
    assert_same(&a.0, &b.0, "left");
    assert_same(&a.1, &b.1, "right");
}

/// A sanity check on the test itself: different songs have to come out different.
#[test]
fn the_comparison_can_fail() {
    let a = render(&random_song(1), 48_000, 48_000, || 512);
    let b = render(&random_song(2), 48_000, 48_000, || 512);
    assert!(a.0.iter().zip(&b.0).any(|(x, y)| (x - y).abs() > TOLERANCE));
}
