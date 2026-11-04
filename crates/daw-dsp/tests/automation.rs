//! Automation, on the renderer. The first test walks the whole registry, so a setting added later is
//! covered without anyone remembering to, and the registry can't develop silent exceptions.

use std::sync::Arc;

use daw_dsp::{Renderer, SongUpdate, compile};
use daw_model::registry::{PARAMS, ParamDef, ParamKind, Scope, index};
use daw_model::time::{TICKS_PER_BAR, TICKS_PER_BEAT};
use daw_model::{DrumSound, Lane, LanePoint, Note, NoteId, Song, Tempo, Tick, Track, TrackId, TrackKind};

const RATE: u32 = 48_000;
const FRAMES: usize = RATE as usize * 3;
/// Where a stepped change is written: on a note, and off the grid of control ticks.
const CHANGE_AT: Tick = TICKS_PER_BEAT * 3 + 77;

fn lane(setting: &str, points: &[(Tick, f32)]) -> Lane {
    Lane { setting: setting.to_string(), points: points.iter().map(|&(tick, value)| LanePoint { tick, value }).collect() }
}

fn note(id: u64, pitch: u8, start: Tick, len: Tick) -> Note {
    Note { id: NoteId(id), pitch, start, len, strength: 0.8 }
}

/// An instrument with everything switched on, so that any setting has something to change: a filter
/// worth moving, a wobble, layers, a shaped tone and a compressor that's working.
fn instrument(id: u32) -> Track {
    let mut t = Track::new(TrackId(id), "Instrument", TrackKind::Instrument);
    for (setting, value) in [
        (index::FILTER_CUTOFF, 900.0),
        (index::FILTER_RESONANCE, 0.5),
        (index::FILTER_ENV_AMOUNT, 3.0),
        (index::LFO_PITCH, 40.0),
        (index::LFO_FILTER, 1.0),
        (index::LFO_AMP, 0.4),
        (index::NOISE_LEVEL, 0.2),
        (index::UNISON_COUNT, 2.0),
    ] {
        t.params.set(setting, value);
    }
    t.notes = (0..12).map(|i| note(i + 1, 36 + (i % 12) as u8, i * TICKS_PER_BEAT / 2, TICKS_PER_BEAT / 4)).collect();
    // One held through everything, so a change has a sound to act on at any moment.
    t.notes.push(note(100, 40, 0, TICKS_PER_BAR * 4));
    // And one on the exact point, for what only new notes pick up.
    t.notes.push(note(101, 52, CHANGE_AT, TICKS_PER_BEAT));
    mixed(t)
}

fn drums(id: u32) -> Track {
    let mut t = Track::new(TrackId(id), "Drums", TrackKind::Drums);
    t.notes = (0..24)
        .map(|i| note(i + 1, DrumSound::ALL[(i % 4) as usize].pitch(), i * TICKS_PER_BEAT / 4, 60))
        .collect();
    for (i, sound) in DrumSound::ALL.iter().enumerate() {
        t.notes.push(note(100 + i as u64, sound.pitch(), CHANGE_AT, 60));
    }
    mixed(t)
}

fn mixed(mut t: Track) -> Track {
    for (setting, value) in [
        (index::EQ_LOW_SHELF_GAIN, 6.0),
        (index::EQ_PEAK1_GAIN, -6.0),
        (index::EQ_PEAK2_GAIN, 6.0),
        (index::EQ_HIGH_SHELF_GAIN, -6.0),
        (index::COMP_BYPASS, 0.0),
        (index::COMP_THRESHOLD, -50.0),
    ] {
        t.params.set(setting, value);
    }
    t
}

/// Something else in the song, so soloing has something to silence.
fn other() -> Track {
    let mut t = Track::new(TrackId(2), "Other", TrackKind::Instrument);
    t.notes.push(note(1, 64, 0, TICKS_PER_BAR * 4));
    t
}

fn song(tracks: Vec<Track>) -> Song {
    Song { tracks: tracks.into_iter().map(Arc::new).collect(), ..Song::default() }
}

fn render(song: &Song, frames: usize) -> (Vec<f32>, Vec<f32>, Renderer) {
    let mut r = Renderer::new(Arc::new(compile(song, RATE)));
    r.play_from(0);
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    for (l, rr) in left.chunks_mut(256).zip(right.chunks_mut(256)) {
        r.process(l, rr);
    }
    (left, right, r)
}

/// Two values far enough apart to tell by ear. In the middle of the range, away from any end that
/// might mean "off".
fn two_values(def: &ParamDef) -> (f32, f32) {
    match def.kind {
        ParamKind::Continuous => (def.denormalize(0.3), def.denormalize(0.8)),
        ParamKind::Stepped { .. } => (def.min, def.max),
    }
}

/// The tracks a setting can act on. This matches every scope, so a new one won't compile unnoticed.
fn tracks_for(def: &ParamDef) -> Vec<Track> {
    match def.scope {
        Scope::Synth => vec![instrument(1)],
        Scope::Drum => vec![drums(1)],
        Scope::Mix => vec![instrument(1), drums(1)],
    }
}

#[test]
fn every_registered_setting_can_be_automated_and_takes_effect() {
    for (i, def) in PARAMS.iter().enumerate() {
        for mut with_lane in tracks_for(def) {
            let (from, to) = two_values(def);
            with_lane.params.set(i, from);
            let mut fixed = with_lane.clone();
            fixed.params.set(i, from);
            with_lane.automation.push(lane(def.id, &[(0, from), (TICKS_PER_BEAT, to)]));

            let (a, _, renderer) = render(&song(vec![with_lane.clone(), other()]), FRAMES);
            let (b, _, _) = render(&song(vec![fixed, other()]), FRAMES);
            let kind = with_lane.kind;

            let biggest = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
            assert!(biggest > 1e-4, "{} on {kind:?} made no difference: {biggest}", def.id);

            let reached = renderer.track_params(TrackId(1)).unwrap().value(i);
            let range = def.max - def.min;
            assert!((reached - to).abs() < range * 0.01, "{} on {kind:?} reached {reached}, not {to}", def.id);
        }
    }
}

/// The spec: a stepped setting changes at the point written, exactly.
#[test]
fn every_stepped_setting_changes_on_its_exact_frame() {
    let frame = Tempo::default().tick_to_frame(CHANGE_AT, RATE) as usize;
    assert_ne!(frame % 32, 0, "the test means nothing on a control tick");
    let stepped = PARAMS.iter().enumerate().filter(|(_, d)| matches!(d.kind, ParamKind::Stepped { .. }));
    let mut seen = 0;
    for (i, def) in stepped {
        for mut with_lane in tracks_for(def) {
            let (from, to) = two_values(def);
            with_lane.params.set(i, from);
            let fixed = with_lane.clone();
            with_lane.automation.push(lane(def.id, &[(0, from), (CHANGE_AT, to)]));
            let kind = with_lane.kind;
            // Some only act on some tracks: a drum track has no wobble or layers.
            let (a, ar, _) = render(&song(vec![with_lane, other()]), frame + 4_800);
            let (b, br, _) = render(&song(vec![fixed, other()]), frame + 4_800);
            assert_eq!(a[..frame], b[..frame], "{} on {kind:?} changed early", def.id);
            assert_eq!(ar[..frame], br[..frame], "{} on {kind:?} changed early", def.id);
            let first = (frame..a.len()).find(|&f| a[f] != b[f] || ar[f] != br[f]);
            let first = first.unwrap_or_else(|| panic!("{} on {kind:?} never changed", def.id));
            // The sound at the frame itself can only differ as far as that sample's fade allows.
            assert!(first - frame <= 8, "{} on {kind:?} changed {} frames late", def.id, first - frame);
            seen += 1;
        }
    }
    assert!(seen >= 5);
}

#[test]
fn drawing_a_rise_raises_the_level_across_those_bars() {
    let mut t = other();
    t.notes[0].len = TICKS_PER_BAR * 8;
    t.automation.push(lane("mix/level", &[(0, -40.0), (TICKS_PER_BAR * 3, 0.0)]));
    let (l, _, _) = render(&song(vec![t]), RATE as usize * 6);
    let level = |bar: f32| {
        let at = (bar * 2.0 * RATE as f32) as usize;
        l[at..at + 2_400].iter().fold(0.0, |p: f32, v| p.max(v.abs()))
    };
    assert!(level(0.5) * 3.0 < level(1.5) && level(1.5) * 2.0 < level(2.5), "{} {} {}", level(0.5), level(1.5), level(2.5));
}

#[test]
fn a_moving_level_has_no_clicks() {
    let mut t = other();
    t.params.set(index::SYNTH_LEVEL, 0.5);
    t.automation.push(lane("mix/level", &[(0, -40.0), (TICKS_PER_BEAT, 6.0), (TICKS_PER_BEAT + 1, -40.0)]));
    let (l, _, _) = render(&song(vec![t.clone()]), RATE as usize);
    let mut steady = t;
    steady.automation.clear();
    steady.params.set(index::TRACK_LEVEL, 6.0);
    let (s, _, _) = render(&song(vec![steady]), RATE as usize);
    let biggest_step = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(biggest_step(&l) <= biggest_step(&s[12_000..]) * 1.05, "even a drop written within one tick");
}

/// The spec: starting at bar 5 starts at the value written for bar 5.
#[test]
fn starting_mid_song_starts_at_the_value_written_there() {
    let bar = |b: u64| TICKS_PER_BAR * (b - 1);
    let start = Tempo::default().tick_to_frame(bar(5), RATE);
    let mut t = other();
    t.notes = vec![note(1, 64, bar(5), TICKS_PER_BAR)];
    t.automation.push(lane("mix/level", &[(bar(1), -32.0), (bar(9), 0.0)]));
    t.automation.push(lane("mix/eq.bypass", &[(bar(1), 1.0), (bar(3), 0.0)]));
    let mut r = Renderer::new(Arc::new(compile(&song(vec![t.clone()]), RATE)));
    r.play_from(start);
    let block = r.track_params(TrackId(2)).unwrap();
    assert!((block.value(index::TRACK_LEVEL) + 16.0).abs() < 0.05, "{}", block.value(index::TRACK_LEVEL));
    assert_eq!(block.value(index::EQ_BYPASS), 0.0, "and a step taken earlier has been taken");

    // It sounds the same as a song fixed at those values, right from the first frame.
    let mut fixed = t;
    fixed.automation.clear();
    fixed.params.set(index::TRACK_LEVEL, -16.0);
    let mut plain = Renderer::new(Arc::new(compile(&song(vec![fixed]), RATE)));
    plain.play_from(start);
    let (mut a, mut b) = (vec![0.0; 480], vec![0.0; 480]);
    let mut other_side = vec![0.0; 480];
    r.process(&mut a, &mut other_side);
    plain.process(&mut b, &mut other_side);
    for (x, y) in a.iter().zip(&b) {
        assert!((x - y).abs() <= y.abs() * 0.01 + 1e-6, "{x} against {y}");
    }
}

/// The spec: removing a lane leaves a fixed value that no longer changes.
#[test]
fn removing_a_lane_returns_the_setting_to_its_fixed_value() {
    let mut t = other();
    t.params.set(index::TRACK_LEVEL, -6.0);
    t.automation.push(lane("mix/level", &[(0, -40.0), (TICKS_PER_BAR * 4, 6.0)]));
    let with = song(vec![t.clone()]);
    let mut without = t;
    without.automation.clear();

    let mut r = Renderer::new(Arc::new(compile(&with, RATE)));
    r.play_from(0);
    let (mut l, mut rr) = (vec![0.0; 24_000], vec![0.0; 24_000]);
    r.process(&mut l, &mut rr);
    assert!(r.track_params(TrackId(2)).unwrap().value(index::TRACK_LEVEL) < -30.0);

    let update = SongUpdate::prepare(Arc::new(compile(&song(vec![without]), RATE)), &[TrackId(2)]);
    drop(r.install(update));
    r.process(&mut l, &mut rr);
    assert!((r.track_params(TrackId(2)).unwrap().value(index::TRACK_LEVEL) + 6.0).abs() < 0.01);
    r.process(&mut l, &mut rr);
    assert!((r.track_params(TrackId(2)).unwrap().value(index::TRACK_LEVEL) + 6.0).abs() < 0.01, "and it stays there");
}

/// A live edit elsewhere can't make an automated setting jump back towards its fixed value.
#[test]
fn an_edit_during_a_rise_changes_nothing_about_it() {
    let mut t = other();
    t.params.set(index::TRACK_LEVEL, 12.0);
    t.automation.push(lane("mix/level", &[(0, -40.0), (TICKS_PER_BAR * 4, 0.0)]));
    t.automation.push(lane("mix/eq.bypass", &[(0, 0.0), (TICKS_PER_BAR, 1.0)]));
    let plain = song(vec![t.clone()]);
    t.notes.push(note(2, 90, TICKS_PER_BAR * 20, 10));
    let edited = song(vec![t]);

    let (mut a, mut control) = (Renderer::new(Arc::new(compile(&plain, RATE))), Renderer::new(Arc::new(compile(&plain, RATE))));
    a.play_from(0);
    control.play_from(0);
    let (mut l, mut r, mut cl, mut cr) = (vec![0.0; 1_000], vec![0.0; 1_000], vec![0.0; 1_000], vec![0.0; 1_000]);
    a.process(&mut l, &mut r);
    control.process(&mut cl, &mut cr);
    drop(a.install(SongUpdate::prepare(Arc::new(compile(&edited, RATE)), &[TrackId(2)])));
    let (mut l, mut r, mut cl, mut cr) = (vec![0.0; 96_000], vec![0.0; 96_000], vec![0.0; 96_000], vec![0.0; 96_000]);
    a.process(&mut l, &mut r);
    control.process(&mut cl, &mut cr);
    assert_eq!(l, cl);
}

#[test]
fn moving_an_automated_control_has_no_effect_on_the_sound() {
    let mut t = other();
    t.automation.push(lane("mix/level", &[(0, -20.0)]));
    let s = song(vec![t]);
    let (mut a, mut b) = (Renderer::new(Arc::new(compile(&s, RATE))), Renderer::new(Arc::new(compile(&s, RATE))));
    a.play_from(0);
    b.play_from(0);
    a.set_param(TrackId(2), index::TRACK_LEVEL, 12.0);
    let (mut l, mut r, mut cl, mut cr) = (vec![0.0; 4_800], vec![0.0; 4_800], vec![0.0; 4_800], vec![0.0; 4_800]);
    a.process(&mut l, &mut r);
    b.process(&mut cl, &mut cr);
    assert_eq!(l, cl);
}

#[test]
fn seeking_while_stopped_puts_settings_where_that_place_says() {
    let mut t = other();
    t.automation.push(lane("mix/level", &[(0, -40.0), (TICKS_PER_BAR, 0.0)]));
    t.automation.push(lane("mix/mute", &[(0, 0.0), (TICKS_PER_BAR, 1.0)]));
    let mut r = Renderer::new(Arc::new(compile(&song(vec![t]), RATE)));
    r.seek(Tempo::default().tick_to_frame(TICKS_PER_BAR, RATE));
    let (mut l, mut rr) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    r.process(&mut l, &mut rr);
    let block = r.track_params(TrackId(2)).unwrap();
    assert!(block.value(index::TRACK_LEVEL).abs() < 0.1);
    assert_eq!(block.value(index::TRACK_MUTE), 1.0);
}

#[test]
fn a_lane_with_no_points_leaves_the_fixed_value_in_charge() {
    let mut t = other();
    t.params.set(index::TRACK_LEVEL, -9.0);
    t.automation.push(lane("mix/level", &[]));
    let mut r = Renderer::new(Arc::new(compile(&song(vec![t]), RATE)));
    r.play_from(0);
    let (mut l, mut rr) = (vec![0.0; 480], vec![0.0; 480]);
    r.process(&mut l, &mut rr);
    assert_eq!(r.track_params(TrackId(2)).unwrap().value(index::TRACK_LEVEL), -9.0);
    r.set_param(TrackId(2), index::TRACK_LEVEL, -3.0);
    r.process(&mut l, &mut rr);
    assert!((r.track_params(TrackId(2)).unwrap().value(index::TRACK_LEVEL) + 3.0).abs() < 1.0, "and it can be moved");
}
