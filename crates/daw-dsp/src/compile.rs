//! Turns the song into what the renderer reads: note events on exact frames, for one sample rate.
//! This runs off the audio thread, and a compiled track only changes when its source track does.

use std::sync::Arc;

use daw_model::automation::position_at;
use daw_model::registry::{PARAMS, ParamKind, ParamValues};
use daw_model::{Song, Tempo, Tick, Track, TrackId, TrackKind};

use crate::meter::TrackTaps;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EventKind {
    On { pitch: u8, strength: f32, seed: u32 },
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteEvent {
    pub frame: u64,
    pub note_id: u64,
    pub kind: EventKind,
}

/// A smooth setting's lane: where it should be at any frame.
pub struct Curve {
    pub index: usize,
    /// (frame, control position), in time order.
    points: Vec<(u64, f32)>,
}

impl Curve {
    pub fn position_at(&self, frame: u64) -> f32 {
        position_at(&self.points, frame, false).expect("a curve is only made from points")
    }
}

/// A stepped setting taking a new value at an exact frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub frame: u64,
    pub index: usize,
    pub value: f32,
}

pub struct CompiledTrack {
    pub id: TrackId,
    pub kind: TrackKind,
    pub params: ParamValues,
    /// In time order. At the same frame a note ends before the next one starts.
    pub events: Vec<NoteEvent>,
    /// Where each note ends, sorted by note id, to find out whether a sounding note still exists
    /// after an edit.
    pub note_ends: Vec<(u64, u64)>,
    pub curves: Vec<Curve>,
    /// In time order, across all of the track's stepped settings. Each lane's first value is here
    /// at frame 0, so what holds at any frame is the last one at or before it.
    pub steps: Vec<Step>,
    /// Where this track publishes what the interface shows. The same one across edits of the track.
    pub taps: Arc<TrackTaps>,
}

impl CompiledTrack {
    /// True if this note exists and hasn't ended by `frame`.
    pub fn still_sounding(&self, note_id: u64, frame: u64) -> bool {
        self.note_ends
            .binary_search_by_key(&note_id, |(id, _)| *id)
            .is_ok_and(|i| self.note_ends[i].1 > frame)
    }

    /// True if a lane decides this setting, so changing its fixed value has no effect on the sound.
    pub fn is_automated(&self, index: usize) -> bool {
        self.curves.iter().any(|c| c.index == index) || self.steps.iter().any(|s| s.index == index)
    }

    /// The first event at or after `frame`.
    pub fn first_event_from(&self, frame: u64) -> usize {
        self.events.partition_point(|e| e.frame < frame)
    }
}

pub struct CompiledSong {
    pub rate: u32,
    pub tempo: Tempo,
    pub tuning_a4_hz: f32,
    pub tracks: Vec<Arc<CompiledTrack>>,
    /// The end of the last note.
    pub length_frames: u64,
}

/// Noise is seeded from where a note is, so each render of a song hears the same noise.
fn note_seed(track: TrackId, tick: Tick, pitch: u8) -> u32 {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = FNV_OFFSET;
    let bytes = (track.0 as u64)
        .to_le_bytes()
        .into_iter()
        .chain(tick.to_le_bytes())
        .chain([pitch]);
    for byte in bytes {
        hash = (hash ^ byte as u64).wrapping_mul(FNV_PRIME);
    }
    (hash ^ (hash >> 32)) as u32
}

fn compile_track(track: &Track, tempo: Tempo, rate: u32, taps: Arc<TrackTaps>) -> CompiledTrack {
    let mut events = Vec::with_capacity(track.notes.len() * 2);
    let mut note_ends = Vec::with_capacity(track.notes.len());
    for n in &track.notes {
        let start = tempo.tick_to_frame(n.start, rate);
        // A very short note still lasts one frame, so it can't end before it starts.
        let end = tempo.tick_to_frame(n.end(), rate).max(start + 1);
        events.push(NoteEvent {
            frame: start,
            note_id: n.id.0,
            kind: EventKind::On {
                pitch: n.pitch,
                strength: n.strength,
                seed: note_seed(track.id, n.start, n.pitch),
            },
        });
        events.push(NoteEvent { frame: end, note_id: n.id.0, kind: EventKind::Off });
        note_ends.push((n.id.0, end));
    }
    events.sort_by_key(|e| (e.frame, matches!(e.kind, EventKind::On { .. }), e.note_id));
    note_ends.sort_unstable();

    let mut curves = Vec::new();
    let mut steps = Vec::new();
    for lane in &track.automation {
        let Some(index) = lane.index() else { continue };
        let def = &PARAMS[index];
        let frame_of = |tick| tempo.tick_to_frame(tick, rate);
        if matches!(def.kind, ParamKind::Stepped { .. }) {
            let mut points = lane.points.iter();
            if let Some(first) = points.next() {
                steps.push(Step { frame: 0, index, value: first.value });
                steps.push(Step { frame: frame_of(first.tick), index, value: first.value });
            }
            steps.extend(points.map(|p| Step { frame: frame_of(p.tick), index, value: p.value }));
        } else if !lane.points.is_empty() {
            let points = lane.points.iter().map(|p| (frame_of(p.tick), def.normalize(p.value))).collect();
            curves.push(Curve { index, points });
        }
    }
    // A stable sort, so a later point in the same lane still wins on a shared frame.
    steps.sort_by_key(|s| s.frame);

    CompiledTrack {
        id: track.id,
        kind: track.kind,
        params: track.params.clone(),
        events,
        note_ends,
        curves,
        steps,
        taps,
    }
}

/// Compiles only the tracks that changed since last time.
pub struct Compiler {
    rate: u32,
    tempo: Tempo,
    done: Vec<(Arc<Track>, Arc<CompiledTrack>)>,
    taps: Vec<(TrackId, Arc<TrackTaps>)>,
}

impl Compiler {
    pub fn new(rate: u32) -> Self {
        Self { rate, tempo: Tempo::default(), done: Vec::new(), taps: Vec::new() }
    }

    /// Where the current song's tracks publish what the interface shows, in song order.
    pub fn taps(&self) -> &[(TrackId, Arc<TrackTaps>)] {
        &self.taps
    }

    pub fn compile(&mut self, song: &Song) -> Arc<CompiledSong> {
        if song.tempo != self.tempo {
            self.done.clear();
            self.tempo = song.tempo;
        }
        let taps: Vec<(TrackId, Arc<TrackTaps>)> = song
            .tracks
            .iter()
            .map(|t| {
                let known = self.taps.iter().find(|(id, _)| *id == t.id);
                (t.id, known.map_or_else(Arc::default, |(_, cell)| cell.clone()))
            })
            .collect();
        self.taps = taps;
        let mut done = Vec::with_capacity(song.tracks.len());
        for (track, (_, taps)) in song.tracks.iter().zip(&self.taps) {
            let earlier = self.done.iter().find(|(t, _)| Arc::ptr_eq(t, track));
            let compiled = earlier.map_or_else(
                || Arc::new(compile_track(track, song.tempo, self.rate, taps.clone())),
                |(_, c)| c.clone(),
            );
            done.push((track.clone(), compiled));
        }
        self.done = done;
        Arc::new(assemble(song, self.rate, self.done.iter().map(|(_, c)| c.clone()).collect()))
    }
}

fn assemble(song: &Song, rate: u32, tracks: Vec<Arc<CompiledTrack>>) -> CompiledSong {
    let length_frames = tracks
        .iter()
        .filter_map(|t| t.events.last().map(|e| e.frame))
        .max()
        .unwrap_or(0);
    CompiledSong {
        rate,
        tempo: song.tempo,
        tuning_a4_hz: song.tuning_a4_hz,
        tracks,
        length_frames,
    }
}

pub fn compile(song: &Song, rate: u32) -> CompiledSong {
    let tracks = song
        .tracks
        .iter()
        .map(|t| Arc::new(compile_track(t, song.tempo, rate, Arc::default())))
        .collect();
    assemble(song, rate, tracks)
}

#[cfg(test)]
mod tests {
    use daw_model::time::TICKS_PER_BAR;
    use daw_model::{Note, NoteId};

    use super::*;

    fn note(id: u64, start: Tick, len: Tick) -> Note {
        Note { id: NoteId(id), pitch: 60, start, len, strength: 0.8 }
    }

    fn song(notes: Vec<Note>) -> Song {
        let mut track = Track::new(TrackId(1), "T", TrackKind::Instrument);
        track.notes = notes;
        Song { tracks: vec![Arc::new(track)], ..Song::default() }
    }

    #[test]
    fn notes_land_on_their_frames() {
        let c = compile(&song(vec![note(1, TICKS_PER_BAR, 480)]), 48_000);
        let e = &c.tracks[0].events;
        assert_eq!((e[0].frame, e[1].frame), (96_000, 96_000 + 12_000));
        assert_eq!(c.length_frames, 108_000);
    }

    #[test]
    fn a_note_ends_before_the_next_one_at_the_same_frame() {
        let c = compile(&song(vec![note(1, 0, 480), note(2, 480, 480)]), 48_000);
        let e = &c.tracks[0].events;
        assert_eq!((e[1].frame, e[1].kind), (12_000, EventKind::Off));
        assert_eq!(e[2].frame, 12_000);
        assert!(matches!(e[2].kind, EventKind::On { .. }));
    }

    #[test]
    fn a_tiny_note_still_ends_after_it_starts() {
        let c = compile(&song(vec![note(1, 0, 0)]), 48_000);
        let e = &c.tracks[0].events;
        assert_eq!((e[0].frame, e[1].frame), (0, 1));
    }

    #[test]
    fn seeds_depend_on_place_and_not_on_anything_else() {
        let a = compile(&song(vec![note(1, 0, 480)]), 48_000);
        let same_place = compile(&song(vec![note(99, 0, 960)]), 48_000);
        let later = compile(&song(vec![note(1, 960, 480)]), 48_000);
        let seed = |c: &CompiledSong| match c.tracks[0].events[0].kind {
            EventKind::On { seed, .. } => seed,
            EventKind::Off => unreachable!(),
        };
        assert_eq!(seed(&a), seed(&same_place));
        assert_ne!(seed(&a), seed(&later));
    }

    #[test]
    fn it_knows_whether_a_note_is_still_sounding() {
        let c = compile(&song(vec![note(5, 0, 480)]), 48_000);
        let t = &c.tracks[0];
        assert!(t.still_sounding(5, 11_999));
        assert!(!t.still_sounding(5, 12_000), "already ended");
        assert!(!t.still_sounding(6, 0), "no such note");
    }

    #[test]
    fn the_compiler_only_redoes_what_changed() {
        let mut s = song(vec![note(1, 0, 480)]);
        s.tracks.push(Arc::new(Track::new(TrackId(2), "Other", TrackKind::Instrument)));
        let mut compiler = Compiler::new(48_000);
        let first = compiler.compile(&s);
        s.track_mut(TrackId(1)).unwrap().notes[0].len = 960;
        let second = compiler.compile(&s);
        assert!(!Arc::ptr_eq(&first.tracks[0], &second.tracks[0]), "this one changed");
        assert!(Arc::ptr_eq(&first.tracks[1], &second.tracks[1]), "this one didn't");
        assert_eq!(second.tracks[0].events[1].frame, 24_000);
    }

    #[test]
    fn a_new_tempo_recompiles_everything() {
        let mut s = song(vec![note(1, 960, 480)]);
        let mut compiler = Compiler::new(48_000);
        let first = compiler.compile(&s);
        s.tempo = Tempo::from_bpm(60.0);
        let second = compiler.compile(&s);
        assert_eq!(first.tracks[0].events[0].frame, 24_000);
        assert_eq!(second.tracks[0].events[0].frame, 48_000);
    }

    #[test]
    fn a_track_keeps_its_taps_across_edits_and_leaves_them_behind_when_it_goes() {
        let mut s = song(vec![note(1, 0, 480)]);
        let mut compiler = Compiler::new(48_000);
        let first = compiler.compile(&s);
        s.track_mut(TrackId(1)).unwrap().notes[0].len = 960;
        let second = compiler.compile(&s);
        assert!(Arc::ptr_eq(&first.tracks[0].taps, &second.tracks[0].taps));
        assert_eq!(compiler.taps().len(), 1);

        s.tracks.clear();
        compiler.compile(&s);
        assert!(compiler.taps().is_empty());
    }

    #[test]
    fn events_can_be_found_by_frame() {
        let c = compile(&song(vec![note(1, 0, 480), note(2, 960, 480)]), 48_000);
        let t = &c.tracks[0];
        assert_eq!(t.first_event_from(0), 0);
        assert_eq!(t.first_event_from(1), 1);
        assert_eq!(t.first_event_from(24_000), 2);
        assert_eq!(t.first_event_from(1_000_000), 4);
    }
}
