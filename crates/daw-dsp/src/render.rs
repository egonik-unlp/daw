//! The song renderer, used unchanged for playback and for export. Control ticks fall on absolute
//! frames and events split the loop at their exact frame, so the output doesn't depend on how the
//! caller divides its buffers.

use std::sync::Arc;

use daw_model::{DrumSound, TrackId, TrackKind};
use daw_model::registry::{ParamValues, index};

use crate::compile::{CompiledSong, CompiledTrack, EventKind};
use crate::compressor::{Compressor, CompressorControls};
use crate::controls::{CONTROL_PERIOD, ParamBlock, SynthControls};
use crate::denormals::enable_flush_to_zero;
use crate::drums::{DrumControls, DrumKit};
use crate::eq::{Eq, EqControls};
use crate::pool::{NoteStart, VoicePool};

const CHUNK: usize = CONTROL_PERIOD as usize;
const LEVEL_SMOOTHING_SECONDS: f32 = 0.005;
const FADING_TRACK_ROOM: usize = 8;
/// An on/off setting counts as on from here up.
const ON: f32 = 0.5;

fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// One track's sound state. Belongs to the renderer by stable track id, not to a snapshot, so a
/// live edit doesn't cut a note off.
pub struct TrackRuntime {
    id: TrackId,
    source: Arc<CompiledTrack>,
    params: ParamBlock,
    controls: SynthControls,
    pool: VoicePool,
    drum_controls: DrumControls,
    kit: DrumKit,
    eq_controls: EqControls,
    eq: Eq,
    compressor_controls: CompressorControls,
    compressor: Compressor,
    next_event: usize,
    next_step: usize,
    /// Removed from the song and fading. It no longer counts towards anyone's solo.
    leaving: bool,
    level: f32,
    level_coefficient: f32,
    left: [f32; CHUNK],
    right: [f32; CHUNK],
}

impl TrackRuntime {
    pub fn new(source: Arc<CompiledTrack>, rate: u32, tuning_a4_hz: f32) -> Self {
        let params = ParamBlock::new(&source.params, rate);
        let controls = SynthControls::new(&params, rate, tuning_a4_hz);
        let drum_controls = DrumControls::new(&params, rate);
        let level = db_to_gain(params.value(index::TRACK_LEVEL));
        let eq_controls = EqControls::new(&params, rate);
        let compressor_controls = CompressorControls::new(&params, rate);
        Self {
            eq: Eq::new(rate, params.value(index::EQ_BYPASS) >= ON),
            compressor: Compressor::new(rate, &compressor_controls),
            eq_controls,
            compressor_controls,
            id: source.id,
            source,
            params,
            controls,
            pool: VoicePool::default(),
            drum_controls,
            kit: DrumKit::default(),
            next_event: 0,
            next_step: 0,
            leaving: false,
            level,
            level_coefficient: 1.0 - (-1.0 / (LEVEL_SMOOTHING_SECONDS * rate as f32)).exp(),
            left: [0.0; CHUNK],
            right: [0.0; CHUNK],
        }
    }

    /// Reads every setting into what the sound-making parts use.
    fn update_controls(&mut self) {
        self.controls.update(&self.params);
        self.drum_controls.update(&self.params);
        self.eq_controls.update(&self.params);
        self.compressor_controls.update(&self.params);
    }

    /// Points every automated setting at what its lane says for `frame`, and picks up the lanes from
    /// there. Nothing has moved yet: the next tick, or a snap, does that.
    fn follow_lanes_from(&mut self, frame: u64) {
        let source = self.source.clone();
        for curve in &source.curves {
            self.params.set_target_position(curve.index, curve.position_at(frame));
        }
        self.next_step = source.steps.partition_point(|s| s.frame <= frame);
        for step in &source.steps[..self.next_step] {
            self.params.set_target(step.index, step.value);
        }
    }

    fn apply_curves(&mut self, frame: u64) {
        for curve in &self.source.curves {
            self.params.set_target_position(curve.index, curve.position_at(frame));
        }
    }

    /// Stepped settings due on this frame, before any note on it, so a note starts with them.
    fn apply_steps(&mut self, frame: u64) {
        let mut any = false;
        while let Some(step) = self.source.steps.get(self.next_step) {
            if step.frame > frame {
                break;
            }
            self.params.set_now(step.index, step.value);
            self.next_step += 1;
            any = true;
        }
        if any {
            self.update_controls();
            self.pool.control(frame, &self.controls);
        }
    }

    fn reset(&mut self, frame: u64) {
        self.pool.stop_now();
        self.kit.stop_now();
        self.follow_lanes_from(frame);
        self.params.snap();
        self.update_controls();
        self.eq.reset(self.params.value(index::EQ_BYPASS) >= ON);
        self.compressor.reset(&self.compressor_controls);
        self.next_event = self.source.first_event_from(frame);
    }

    fn is_soloed(&self) -> bool {
        !self.leaving && self.params.value(index::TRACK_SOLO) >= ON
    }

    /// The gain this track is heading for. A solo anywhere overrides every mute.
    fn target_level(&self, any_solo: bool) -> f32 {
        let audible = if any_solo {
            self.is_soloed() || self.leaving
        } else {
            self.params.value(index::TRACK_MUTE) < ON
        };
        if audible { db_to_gain(self.params.value(index::TRACK_LEVEL)) } else { 0.0 }
    }

    fn control_tick(&mut self, frame: u64) {
        if self.params.tick() {
            self.update_controls();
        }
        self.pool.control(frame, &self.controls);
    }

    fn is_silent(&self) -> bool {
        self.pool.all_idle() && self.kit.is_silent() && self.eq.is_quiet()
    }

    fn note_on(&mut self, start: NoteStart, pitch: u8) {
        match self.source.kind {
            TrackKind::Instrument => self.pool.note_on(start, &self.controls),
            // Anything else on a drum track has no sound to play.
            TrackKind::Drums => {
                if let Some(sound) = DrumSound::from_pitch(pitch) {
                    self.kit.hit(sound, start.strength, start.seed);
                }
            }
        }
    }

    fn apply_events(&mut self, frame: u64) {
        while let Some(e) = self.source.events.get(self.next_event) {
            if e.frame > frame {
                break;
            }
            match e.kind {
                EventKind::On { pitch, strength, seed } if e.frame == frame => {
                    let start = NoteStart {
                        note_id: e.note_id,
                        pitch: pitch as f32,
                        strength,
                        seed,
                        frame,
                    };
                    self.note_on(start, pitch);
                }
                // A start that has already passed isn't re-triggered.
                EventKind::On { .. } => {}
                EventKind::Off => self.pool.note_off(e.note_id),
            }
            self.next_event += 1;
        }
    }

    /// Renders `frames` frames and adds them to the song's output.
    fn render_into(&mut self, frames: usize, any_solo: bool, out_l: &mut [f32], out_r: &mut [f32]) {
        self.left[..frames].fill(0.0);
        self.right[..frames].fill(0.0);
        self.pool.render(&mut self.left[..frames], &mut self.right[..frames], &self.controls);
        self.kit.render(&mut self.left[..frames], &mut self.right[..frames], &self.drum_controls);

        self.eq.process(&mut self.left[..frames], &mut self.right[..frames], &self.eq_controls);
        // After the EQ, so what the EQ does shows in the spectrum, and before anything that isn't tone.
        self.source.taps.audio.push(&self.left[..frames], &self.right[..frames]);
        let reduction =
            self.compressor.process(&mut self.left[..frames], &mut self.right[..frames], &self.compressor_controls);
        self.source.taps.reduction.record(reduction);

        let target = self.target_level(any_solo);
        let mut peak = 0f32;
        for i in 0..frames {
            self.level += (target - self.level) * self.level_coefficient;
            let (l, r) = (self.left[i] * self.level, self.right[i] * self.level);
            out_l[i] += l;
            out_r[i] += r;
            peak = peak.max(l.abs()).max(r.abs());
        }
        self.source.taps.meter.record(peak);
    }
}

/// A new song to install. Everything it needs is allocated beforehand, off the audio thread.
pub struct SongUpdate {
    pub song: Arc<CompiledSong>,
    /// State for tracks the renderer doesn't have yet.
    pub added: Vec<TrackRuntime>,
    /// Empty, with room for the new tracks and some of the old ones.
    pub storage: Vec<TrackRuntime>,
}

impl SongUpdate {
    /// Prepares `song` off the audio thread. `previous_song` holds the tracks of the song installed
    /// or prepared just before this one: the renderer is sure to have those.
    pub fn prepare(song: Arc<CompiledSong>, previous_song: &[TrackId]) -> Self {
        let added: Vec<TrackRuntime> = song
            .tracks
            .iter()
            .filter(|t| !previous_song.contains(&t.id))
            .map(|t| TrackRuntime::new(t.clone(), song.rate, song.tuning_a4_hz))
            .collect();
        Self {
            // A little room for tracks fading out. If there's more than that, they stop at once.
            storage: Vec::with_capacity(song.tracks.len() + FADING_TRACK_ROOM),
            added,
            song,
        }
    }
}

/// What a song swap leaves behind. Dropping it frees memory, so it must leave the audio thread.
pub struct Retired {
    pub song: Arc<CompiledSong>,
    pub added: Vec<TrackRuntime>,
    pub storage: Vec<TrackRuntime>,
}

pub struct Renderer {
    rate: u32,
    song: Arc<CompiledSong>,
    tracks: Vec<TrackRuntime>,
    position: u64,
    playing: bool,
    /// Keeps control ticks running for tails after a stop, when the song position stands still.
    tail_clock: u64,
}

impl Renderer {
    /// Off the audio thread. The renderer starts stopped, at the start of the song.
    pub fn new(song: Arc<CompiledSong>) -> Self {
        let tracks = song
            .tracks
            .iter()
            .map(|t| TrackRuntime::new(t.clone(), song.rate, song.tuning_a4_hz))
            .collect();
        Self {
            rate: song.rate,
            song,
            tracks,
            position: 0,
            playing: false,
            tail_clock: 0,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn position(&self) -> u64 {
        self.position
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn song(&self) -> &Arc<CompiledSong> {
        &self.song
    }

    pub fn track_ids(&self) -> impl Iterator<Item = TrackId> + '_ {
        self.tracks.iter().map(|t| t.id)
    }

    /// A track's current sound and level, for hearing a note through it.
    pub fn track_params(&self, track: TrackId) -> Option<&ParamBlock> {
        self.tracks.iter().find(|t| t.id == track).map(|t| &t.params)
    }

    pub fn track_kind(&self, track: TrackId) -> Option<TrackKind> {
        self.tracks.iter().find(|t| t.id == track).map(|t| t.source.kind)
    }

    /// How many voices are sounding and how many partials they're running, across all tracks.
    pub fn load(&self) -> (usize, usize) {
        self.tracks.iter().fold((0, 0), |(voices, partials), t| {
            let (v, p) = t.pool.load();
            (voices + v + t.kit.sounding(), partials + p)
        })
    }

    /// True if nothing is sounding, on any track.
    pub fn is_silent(&self) -> bool {
        self.tracks.iter().all(TrackRuntime::is_silent)
    }

    /// Starts playing from `frame`. From a stop this resets all sound state, so a run from the
    /// start matches an export. If already playing, this is a jump: the same reset applies.
    pub fn play_from(&mut self, frame: u64) {
        self.position = frame;
        self.playing = true;
        for t in self.tracks.iter_mut() {
            t.reset(frame);
        }
        let any_solo = self.any_solo();
        for t in self.tracks.iter_mut() {
            t.level = t.target_level(any_solo);
        }
    }

    fn any_solo(&self) -> bool {
        self.tracks.iter().any(TrackRuntime::is_soloed)
    }

    /// Sounding notes enter their release, and the position stays where it is.
    pub fn stop(&mut self) {
        if self.playing {
            self.playing = false;
            self.tail_clock = self.position;
            for t in self.tracks.iter_mut() {
                t.pool.release_all();
            }
        }
    }

    /// Moves the position while stopped. Notes aren't affected.
    pub fn seek(&mut self, frame: u64) {
        if !self.playing {
            self.position = frame;
            for t in self.tracks.iter_mut() {
                t.follow_lanes_from(frame);
            }
        }
    }

    /// Changes a setting without recompiling. Unknown tracks are ignored, because a track may have
    /// been removed while this change was on its way.
    pub fn set_param(&mut self, track: TrackId, index: usize, value: f32) {
        if let Some(t) = self.tracks.iter_mut().find(|t| t.id == track) {
            // While a lane decides this setting, its fixed value only matters once the lane has gone.
            if !t.source.is_automated(index) {
                t.params.set_target(index, value);
            }
        }
    }

    /// Swaps in a new song without allocating. Sounding notes carry on if they still exist, and
    /// tracks that have left fade out quickly. What comes back must be dropped off the audio thread.
    pub fn install(&mut self, update: SongUpdate) -> Retired {
        let SongUpdate { song, mut added, mut storage } = update;

        // The musical position survives a tempo change. No time passes for what is sounding, so
        // voices and any tail carry on from the new frame.
        if song.tempo != self.song.tempo {
            let tick = self.song.tempo.frame_to_tick(self.position, self.rate);
            self.position = song.tempo.tick_to_frame(tick, self.rate);
            self.tail_clock = self.position;
            for t in self.tracks.iter_mut() {
                t.pool.rebase(self.position);
            }
        }

        for source in &song.tracks {
            let existing = self.tracks.iter().position(|t| t.id == source.id).map(|i| self.tracks.swap_remove(i));
            let Some(mut t) = existing.or_else(|| {
                let i = added.iter().position(|t| t.id == source.id)?;
                Some(added.swap_remove(i))
            }) else {
                continue;
            };
            t.params.set_targets(&source.params);
            t.leaving = false;
            t.source = source.clone();
            t.next_event = source.first_event_from(self.position);
            t.follow_lanes_from(self.position);
            let position = self.position;
            let source = &t.source;
            t.pool.release_unless(|id| source.still_sounding(id, position));
            storage.push(t);
        }

        // Whatever is left has been removed from the song. Those still sounding fade out; the rest
        // stay behind in the old list, which leaves with the retired song.
        let mut i = 0;
        while i < self.tracks.len() {
            if self.tracks[i].is_silent() || storage.len() == storage.capacity() {
                i += 1;
            } else {
                let mut t = self.tracks.swap_remove(i);
                t.pool.steal_all();
                t.kit.choke_all();
                t.leaving = true;
                storage.push(t);
            }
        }

        let old_tracks = std::mem::replace(&mut self.tracks, storage);
        let old_song = std::mem::replace(&mut self.song, song);
        Retired { song: old_song, added, storage: old_tracks }
    }

    /// Renders into two buffers of the same length, replacing what they held.
    pub fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        // Here and not left to callers, so playback and export can't differ on quiet tails.
        enable_flush_to_zero();
        out_l.fill(0.0);
        out_r.fill(0.0);
        let len = out_l.len();
        let mut done = 0;
        while done < len {
            let clock = if self.playing { self.position } else { self.tail_clock };

            if self.playing {
                for t in self.tracks.iter_mut() {
                    t.apply_steps(clock);
                }
            }
            if clock.is_multiple_of(CONTROL_PERIOD) {
                for t in self.tracks.iter_mut() {
                    if self.playing {
                        t.apply_curves(clock);
                    }
                    t.control_tick(clock);
                }
            }
            if self.playing {
                for t in self.tracks.iter_mut() {
                    t.apply_events(clock);
                }
            }

            let to_tick = (CONTROL_PERIOD - clock % CONTROL_PERIOD) as usize;
            let mut chunk = to_tick.min(len - done);
            if self.playing {
                for t in &self.tracks {
                    if let Some(e) = t.source.events.get(t.next_event) {
                        chunk = chunk.min((e.frame - clock) as usize);
                    }
                    if let Some(s) = t.source.steps.get(t.next_step) {
                        chunk = chunk.min((s.frame - clock) as usize);
                    }
                }
            }

            let any_solo = self.any_solo();
            for t in self.tracks.iter_mut() {
                t.render_into(chunk, any_solo, &mut out_l[done..done + chunk], &mut out_r[done..done + chunk]);
            }

            done += chunk;
            if self.playing {
                self.position += chunk as u64;
            } else {
                self.tail_clock += chunk as u64;
            }
        }
    }
}

/// The settings a [`Renderer`] would use for one note, for tools outside the app.
pub fn controls_for(values: &ParamValues, rate: u32, tuning_a4_hz: f32) -> SynthControls {
    SynthControls::new(&ParamBlock::new(values, rate), rate, tuning_a4_hz)
}

#[cfg(test)]
mod tests {
    use daw_model::time::{TICKS_PER_BAR, TICKS_PER_BEAT};
    use daw_model::{Note, NoteId, Song, Tempo, Track, TrackKind};

    use super::*;
    use crate::compile::compile;

    const RATE: u32 = 48_000;

    fn track(id: u32, notes: &[(u64, u8, u64, u64)]) -> Track {
        let mut t = Track::new(TrackId(id), "T", TrackKind::Instrument);
        t.notes = notes
            .iter()
            .map(|&(note, pitch, start, len)| Note {
                id: NoteId(note),
                pitch,
                start,
                len,
                strength: 0.8,
            })
            .collect();
        t
    }

    fn song(tracks: Vec<Track>) -> Song {
        Song { tracks: tracks.into_iter().map(Arc::new).collect(), ..Song::default() }
    }

    fn renderer(s: &Song) -> Renderer {
        Renderer::new(Arc::new(compile(s, RATE)))
    }

    fn run(r: &mut Renderer, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let mut l = vec![0.0; frames];
        let mut rr = vec![0.0; frames];
        r.process(&mut l, &mut rr);
        (l, rr)
    }

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0, |p, v| p.max(v.abs()))
    }

    fn first_sound(s: &[f32]) -> Option<usize> {
        s.iter().position(|v| *v != 0.0)
    }

    #[test]
    fn a_note_starts_on_its_exact_frame() {
        let beat = TICKS_PER_BEAT;
        let s = song(vec![track(1, &[(1, 60, beat, beat)])]);
        let mut r = renderer(&s);
        r.play_from(0);
        let (l, _) = run(&mut r, 48_000);
        assert_eq!(first_sound(&l), Some(24_000));
    }

    #[test]
    fn events_at_the_same_position_start_together_across_tracks() {
        let beat = TICKS_PER_BEAT * 3 + 7;
        let a = song(vec![track(1, &[(1, 60, beat, 960)])]);
        let b = song(vec![track(2, &[(1, 72, beat, 960)])]);
        let frame = Tempo::default().tick_to_frame(beat, RATE) as usize;
        for s in [a, b] {
            let mut r = renderer(&s);
            r.play_from(0);
            let (l, _) = run(&mut r, frame + 500);
            assert_eq!(first_sound(&l), Some(frame));
        }
    }

    #[test]
    fn overlapping_notes_are_both_heard() {
        let one = song(vec![track(1, &[(1, 60, 0, 3840)])]);
        let two = song(vec![track(1, &[(1, 60, 0, 3840), (2, 67, 480, 3840)])]);
        let (mut a, mut b) = (renderer(&one), renderer(&two));
        a.play_from(0);
        b.play_from(0);
        let (la, _) = run(&mut a, 48_000);
        let (lb, _) = run(&mut b, 48_000);
        assert!(peak(&lb[24_000..]) > peak(&la[24_000..]) * 1.2);
    }

    #[test]
    fn stop_lets_notes_release_and_then_nothing_continues() {
        let s = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR * 100)])]);
        let mut r = renderer(&s);
        r.play_from(0);
        run(&mut r, 48_000);
        let position = r.position();
        r.stop();
        let (tail, _) = run(&mut r, 48_000);
        assert_eq!(r.position(), position, "the position holds");
        assert!(peak(&tail[..480]) > 0.0, "no hard cut");
        assert!(r.is_silent(), "the release ended");
        assert_eq!(peak(&tail[47_000..]), 0.0);
    }

    #[test]
    fn starting_mid_song_does_not_retrigger_earlier_notes() {
        let s = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR), (2, 64, TICKS_PER_BAR * 2, 960)])]);
        let mut r = renderer(&s);
        r.play_from(Tempo::default().tick_to_frame(TICKS_PER_BAR / 2, RATE));
        let (l, _) = run(&mut r, 48_000);
        assert_eq!(peak(&l), 0.0, "the first note began earlier, so it isn't heard");
        // The second note starts at bar 3: 4 s in, and 1 s has played from the 1 s mark.
        let (l, _) = run(&mut r, 48_000 * 2 + 1000);
        assert_eq!(first_sound(&l), Some(48_000 * 2));
    }

    #[test]
    fn playing_from_stop_gives_the_same_sound_each_time() {
        let mut values = ParamValues::default();
        values.set(index::NOISE_LEVEL, 0.5);
        let mut t = track(1, &[(1, 60, 0, 1920), (2, 64, 960, 1920)]);
        t.params = values;
        let s = song(vec![t]);
        let mut r = renderer(&s);
        r.play_from(0);
        let first = run(&mut r, 24_000);
        r.stop();
        run(&mut r, 1000);
        r.play_from(0);
        let second = run(&mut r, 24_000);
        assert_eq!(first, second);
    }

    #[test]
    fn a_setting_change_arrives_without_a_click() {
        let s = song(vec![track(1, &[(1, 69, 0, TICKS_PER_BAR * 10)])]);
        let (mut changed, mut steady) = (renderer(&s), renderer(&s));
        changed.play_from(0);
        steady.play_from(0);
        run(&mut changed, 24_000);
        run(&mut steady, 24_000);
        changed.set_param(TrackId(1), index::TRACK_LEVEL, -60.0);
        let (l, _) = run(&mut changed, 2_400);
        let (reference, _) = run(&mut steady, 2_400);
        let (end, _) = run(&mut changed, 2_400);
        let biggest_step = |s: &[f32]| s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(peak(&end) < 0.01, "the change took effect");
        // A click would be a jump larger than the waveform makes by itself.
        assert!(biggest_step(&l) <= biggest_step(&reference) * 1.01);
    }

    #[test]
    fn a_sounding_note_survives_an_edit_elsewhere() {
        let before = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR * 4)])]);
        let after = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR * 4), (2, 72, TICKS_PER_BAR, 960)])]);
        let mut r = renderer(&before);
        let mut control = renderer(&before);
        r.play_from(0);
        control.play_from(0);
        run(&mut r, 1000);
        run(&mut control, 1000);
        let update = SongUpdate::prepare(Arc::new(compile(&after, RATE)), &[TrackId(1)]);
        drop(r.install(update));
        let (a, _) = run(&mut r, 10_000);
        let (b, _) = run(&mut control, 10_000);
        assert_eq!(a, b, "not disturbed in any way");
    }

    #[test]
    fn deleting_a_sounding_note_ends_it_and_doesnt_leave_it_hanging() {
        let before = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR * 4)])]);
        let after = song(vec![track(1, &[])]);
        let mut r = renderer(&before);
        r.play_from(0);
        run(&mut r, 1000);
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&after, RATE)), &[TrackId(1)])));
        run(&mut r, 48_000);
        assert!(r.is_silent());
    }

    #[test]
    fn a_deleted_track_fades_out_quickly_and_goes_away() {
        let before = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR * 4)]), track(2, &[])]);
        let after = song(vec![track(2, &[])]);
        let mut r = renderer(&before);
        r.play_from(0);
        let (before_swap, _) = run(&mut r, 4_800);
        let both = [TrackId(1), TrackId(2)];
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&after, RATE)), &both)));
        let (l, _) = run(&mut r, 960);
        assert!(r.is_silent(), "silent within 20 ms");
        let jump = (l[0] - before_swap[before_swap.len() - 1]).abs();
        assert!(jump < peak(&before_swap) * 0.3, "no click: {jump}");

        // The next swap clears it out.
        assert_eq!(r.track_ids().count(), 2);
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&after, RATE)), &[TrackId(2)])));
        assert_eq!(r.track_ids().collect::<Vec<_>>(), vec![TrackId(2)]);
    }

    /// Undoing a track's deletion, both while it fades and after it has gone.
    #[test]
    fn a_deleted_track_can_come_back() {
        let with = song(vec![track(1, &[(1, 60, TICKS_PER_BEAT * 2, 960)]), track(2, &[])]);
        let without = song(vec![track(2, &[])]);
        let both = [TrackId(1), TrackId(2)];
        let one = [TrackId(2)];
        let mut r = renderer(&with);
        r.play_from(0);
        run(&mut r, 100);

        drop(r.install(SongUpdate::prepare(Arc::new(compile(&without, RATE)), &both)));
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&with, RATE)), &one)));
        assert_eq!(r.track_ids().count(), 2, "back while it may still have been fading");

        drop(r.install(SongUpdate::prepare(Arc::new(compile(&without, RATE)), &both)));
        run(&mut r, 960);
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&without, RATE)), &one)));
        assert_eq!(r.track_ids().count(), 1, "gone");
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&with, RATE)), &one)));
        let (l, _) = run(&mut r, 48_000);
        assert!(peak(&l) > 0.0, "and it plays again");
    }

    #[test]
    fn many_tracks_removed_at_once_never_grow_the_storage() {
        let many: Vec<Track> = (0..30).map(|i| track(i, &[(1, 60, 0, 3840)])).collect();
        let ids: Vec<TrackId> = (0..30).map(TrackId).collect();
        let mut r = renderer(&song(many));
        r.play_from(0);
        run(&mut r, 100);
        let update = SongUpdate::prepare(Arc::new(compile(&song(vec![]), RATE)), &ids);
        let capacity = update.storage.capacity();
        drop(r.install(update));
        assert!(r.track_ids().count() <= capacity);
    }

    #[test]
    fn a_new_track_can_arrive_during_playback() {
        let before = song(vec![track(1, &[])]);
        let after = song(vec![track(1, &[]), track(2, &[(1, 60, TICKS_PER_BEAT, 960)])]);
        let mut r = renderer(&before);
        r.play_from(0);
        run(&mut r, 1000);
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&after, RATE)), &[TrackId(1)])));
        let (l, _) = run(&mut r, 24_000);
        assert_eq!(first_sound(&l), Some(24_000 - 1000));
    }

    /// A faster tempo moves the frame position backwards, under notes that are sounding.
    #[test]
    fn sounding_notes_ride_out_a_tempo_change_in_either_direction() {
        let held = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR * 1000)])]);
        let (mut faster, mut slower) = (held.clone(), held.clone());
        faster.tempo = Tempo::from_bpm(240.0);
        slower.tempo = Tempo::from_bpm(30.0);
        for changed in [faster, slower] {
            let mut r = renderer(&held);
            r.play_from(0);
            run(&mut r, 48_000);
            drop(r.install(SongUpdate::prepare(Arc::new(compile(&changed, RATE)), &[TrackId(1)])));
            let (l, _) = run(&mut r, 48_000);
            assert!(l.iter().all(|v| v.is_finite()));
            assert!(peak(&l[..4_800]) > 0.05, "the note carries on");
        }
    }

    /// The same, during a stop's tail, where the song position isn't moving at all.
    #[test]
    fn a_tail_rides_out_a_tempo_change() {
        let held = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR * 1000)])]);
        let mut faster = held.clone();
        faster.tempo = Tempo::from_bpm(240.0);
        let mut r = renderer(&held);
        r.play_from(0);
        run(&mut r, 48_000);
        r.stop();
        run(&mut r, 100);
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&faster, RATE)), &[TrackId(1)])));
        run(&mut r, 48_000);
        assert!(r.is_silent());
    }

    #[test]
    fn a_tempo_change_keeps_the_musical_position() {
        let mut slower = song(vec![track(1, &[])]);
        let original = slower.clone();
        slower.tempo = Tempo::from_bpm(60.0);
        let mut r = renderer(&original);
        r.play_from(0);
        run(&mut r, 48_000);
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&slower, RATE)), &[TrackId(1)])));
        assert_eq!(r.position(), 96_000, "beat 3 at 120 BPM is beat 3 at 60 BPM");
    }

    fn level_of(s: &[f32]) -> f32 {
        peak(&s[s.len() / 2..])
    }

    #[test]
    fn a_muted_track_is_silent_and_its_setting_can_be_changed_live() {
        let mut t = track(1, &[(1, 60, 0, TICKS_PER_BAR * 4)]);
        t.params.set(index::TRACK_MUTE, 1.0);
        let mut r = renderer(&song(vec![t]));
        r.play_from(0);
        let (l, _) = run(&mut r, 4_800);
        assert_eq!(peak(&l), 0.0);
        r.set_param(TrackId(1), index::TRACK_MUTE, 0.0);
        let (l, _) = run(&mut r, 4_800);
        assert!(level_of(&l) > 0.0, "it comes back");
    }

    #[test]
    fn solo_overrides_mute_and_silences_the_rest() {
        let (a, b) = (track(1, &[(1, 60, 0, TICKS_PER_BAR)]), track(2, &[(1, 72, 0, TICKS_PER_BAR)]));
        let alone = |t: &Track| {
            let mut r = renderer(&song(vec![t.clone()]));
            r.play_from(0);
            run(&mut r, 4_800).0
        };
        let mut muted_a = a.clone();
        muted_a.params.set(index::TRACK_MUTE, 1.0);
        muted_a.params.set(index::TRACK_SOLO, 1.0);

        let mut r = renderer(&song(vec![muted_a.clone(), b.clone()]));
        r.play_from(0);
        let (l, _) = run(&mut r, 4_800);
        assert_eq!(l, alone(&muted_a), "only the soloed track, though it's muted");
        assert!(peak(&alone(&b)) > 0.0);
    }

    #[test]
    fn muting_fades_rather_than_clicking() {
        let s = song(vec![track(1, &[(1, 69, 0, TICKS_PER_BAR * 10)])]);
        let (mut changed, mut steady) = (renderer(&s), renderer(&s));
        changed.play_from(0);
        steady.play_from(0);
        run(&mut changed, 24_000);
        run(&mut steady, 24_000);
        changed.set_param(TrackId(1), index::TRACK_MUTE, 1.0);
        let (l, _) = run(&mut changed, 2_400);
        let (reference, _) = run(&mut steady, 2_400);
        let biggest_step = |s: &[f32]| s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(biggest_step(&l) <= biggest_step(&reference) * 1.01);
        assert!(peak(&l[2_000..]) < 1e-3, "and it's gone");
    }

    #[test]
    fn deleting_a_soloed_track_gives_the_others_back() {
        let mut soloed = track(1, &[(1, 60, 0, TICKS_PER_BAR * 4)]);
        soloed.params.set(index::TRACK_SOLO, 1.0);
        let other = track(2, &[(1, 72, 0, TICKS_PER_BAR * 4)]);
        let mut r = renderer(&song(vec![soloed, other.clone()]));
        r.play_from(0);
        run(&mut r, 1_000);
        let both = [TrackId(1), TrackId(2)];
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&song(vec![other]), RATE)), &both)));
        let (l, _) = run(&mut r, 4_800);
        assert!(level_of(&l) > 0.0, "the fading track no longer holds the solo");
    }

    #[test]
    fn meters_report_each_track_after_its_level() {
        let mut quiet = track(1, &[(1, 60, 0, TICKS_PER_BAR)]);
        quiet.params.set(index::TRACK_LEVEL, -20.0);
        let loud = track(2, &[(1, 60, 0, TICKS_PER_BAR)]);
        let compiled = Arc::new(compile(&song(vec![quiet, loud]), RATE));
        let mut r = Renderer::new(compiled.clone());
        r.play_from(0);
        run(&mut r, 4_800);
        let (a, b) = (compiled.tracks[0].taps.meter.take(), compiled.tracks[1].taps.meter.take());
        assert!(a > 0.0 && (a / b - 0.1).abs() < 0.01, "{a} against {b}");
        run(&mut r, 32);
        r.stop();
    }

    /// The spec's scenario, on a whole track: uneven notes come closer together, and the display moves.
    #[test]
    fn compression_evens_out_notes_of_uneven_strength() {
        let bar = TICKS_PER_BAR;
        let notes = |t: &mut Track| {
            t.notes[0].strength = 1.0;
            t.notes[1].strength = 0.1;
        };
        let mut plain = track(1, &[(1, 60, 0, bar), (2, 60, bar, bar)]);
        notes(&mut plain);
        let mut compressed = plain.clone();
        compressed.params.set(index::COMP_BYPASS, 0.0);
        compressed.params.set(index::COMP_THRESHOLD, -30.0);
        compressed.params.set(index::COMP_RATIO, 8.0);

        let spread = |t: Track| {
            let compiled = Arc::new(compile(&song(vec![t]), RATE));
            let taps = compiled.tracks[0].taps.clone();
            let mut r = Renderer::new(compiled);
            r.play_from(0);
            // Each note's second half, past its attack and the compressor's reaction.
            run(&mut r, 48_000);
            taps.reduction.take();
            let (first, _) = run(&mut r, 48_000);
            let on_loud = taps.reduction.take();
            // The compressor is still letting go of the loud note as the quiet one starts.
            run(&mut r, 48_000);
            taps.reduction.take();
            let (second, _) = run(&mut r, 48_000);
            let on_quiet = taps.reduction.take();
            (20.0 * (peak(&first) / peak(&second)).log10(), on_loud, on_quiet)
        };
        let (before, loud_before, _) = spread(plain);
        let (after, on_loud, on_quiet) = spread(compressed);
        assert_eq!(loud_before, 0.0, "bypassed, it reports nothing");
        assert!(before > 15.0, "they started far apart: {before} dB");
        assert!(after < before * 0.6, "{before} dB became {after} dB");
        assert!(on_loud > on_quiet + 5.0, "the display moves on the loud one: {on_loud} against {on_quiet}");
    }

    #[test]
    fn a_new_track_sounds_the_same_with_the_eq_bypassed_or_flat() {
        let mut flat = track(1, &[(1, 45, 0, TICKS_PER_BAR)]);
        let plain = flat.clone();
        flat.params.set(index::EQ_LOW_CUT, 500.0);
        flat.params.set(index::EQ_BYPASS, 1.0);
        let (mut a, mut b) = (renderer(&song(vec![plain])), renderer(&song(vec![flat])));
        a.play_from(0);
        b.play_from(0);
        assert_eq!(run(&mut a, 24_000), run(&mut b, 24_000), "bypassed sounds as with no EQ at all");
    }

    #[test]
    fn a_compressor_forgets_everything_on_play_from_stop() {
        let mut t = track(1, &[(1, 60, 0, TICKS_PER_BAR * 4)]);
        t.params.set(index::COMP_BYPASS, 0.0);
        t.params.set(index::COMP_THRESHOLD, -40.0);
        t.params.set(index::EQ_PEAK1_GAIN, 12.0);
        let mut r = renderer(&song(vec![t]));
        r.play_from(0);
        let first = run(&mut r, 24_000);
        run(&mut r, 24_000);
        r.stop();
        run(&mut r, 100);
        r.play_from(0);
        assert_eq!(run(&mut r, 24_000), first);
    }

    /// How high in the sound its energy sits, roughly: how much it changes from sample to sample.
    fn sharpness(s: &[f32]) -> f32 {
        let moved: f32 = s.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        let held: f32 = s.iter().map(|v| v.abs()).sum();
        moved / held.max(1e-9)
    }

    /// The spec's scenario: Bright up is brighter, while the note plays, with no click.
    #[test]
    fn moving_bright_up_on_a_held_note_brightens_it_without_a_click() {
        for (name, sound) in daw_model::STARTING_SOUNDS.iter().map(|s| (s.name, s)) {
            let mut t = track(1, &[(1, 45, 0, TICKS_PER_BAR * 8)]);
            daw_model::apply_sound(&mut t, name, &sound.values());
            // Held steady, whatever the sound's own envelope wants to do, to compare like with like.
            t.params.set(index::AMP_SUSTAIN, 0.8);
            t.params.set(index::AMP_ATTACK, 0.01);
            t.params.set(index::AMP_DECAY, 0.01);
            t.params.set(index::FILTER_ENV_AMOUNT, 0.0);
            t.params.set(index::LFO_AMP, 0.0);
            let s = song(vec![t]);
            let (mut moved, mut steady) = (renderer(&s), renderer(&s));
            moved.play_from(0);
            steady.play_from(0);
            let (before, _) = run(&mut moved, 48_000);
            let (reference, _) = run(&mut steady, 48_000);
            moved.set_param(TrackId(1), index::MACRO_BRIGHT, 1.0);
            let (during, _) = run(&mut moved, 4_800);
            let (after, _) = run(&mut moved, 24_000);
            let (steady_after, _) = run(&mut steady, 28_800);
            let tail = &before[24_000..];
            assert!(sharpness(&after) > sharpness(tail) * 1.15, "{name}: {} against {}", sharpness(&after), sharpness(tail));
            let biggest = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            let allowed = biggest(&reference[24_000..]).max(biggest(&steady_after)).max(biggest(&after)) * 1.1;
            assert!(biggest(&during) <= allowed, "{name}: a click of {} against {allowed}", biggest(&during));
        }
    }

    #[test]
    fn body_moves_the_low_harmonics_and_coming_back_sounds_the_same() {
        let mut t = track(1, &[(1, 45, 0, TICKS_PER_BAR * 8)]);
        t.params.set(index::MACRO_BODY, -1.0);
        let thin = render_of(&t);
        t.params.set(index::MACRO_BODY, 1.0);
        let full = render_of(&t);
        assert!(peak(&full) > peak(&thin) * 1.2, "{} against {}", peak(&full), peak(&thin));
        t.params.set(index::MACRO_BODY, 0.0);
        let mut plain = track(1, &[(1, 45, 0, TICKS_PER_BAR * 8)]);
        plain.params.set(index::MACRO_BODY, 0.0);
        assert_eq!(render_of(&t), render_of(&plain), "back at zero it's what it was");
    }

    #[test]
    fn punch_makes_a_note_start_sooner_and_fall_further() {
        let mut t = track(1, &[(1, 45, 0, TICKS_PER_BAR * 2)]);
        t.params.set(index::AMP_ATTACK, 0.05);
        t.params.set(index::MACRO_PUNCH, 1.0);
        let hard = render_of(&t);
        t.params.set(index::MACRO_PUNCH, -1.0);
        let soft = render_of(&t);
        assert!(peak(&hard[..480]) > peak(&soft[..480]) * 2.0, "{} against {}", peak(&hard[..480]), peak(&soft[..480]));
        assert!(peak(&hard[40_000..]) < peak(&soft[40_000..]), "and holds lower");
    }

    #[test]
    fn motion_makes_a_held_note_move() {
        let mut t = track(1, &[(1, 45, 0, TICKS_PER_BAR * 8)]);
        t.params.set(index::FILTER_CUTOFF, 1_000.0);
        let spread_of = |x: &[f32]| {
            // Loudness over short stretches, which a single sample's peak would hide.
            let loudness = x.chunks(2_400).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt());
            let (low, high) = loudness.fold((f32::MAX, 0f32), |(l, h), p| (l.min(p), h.max(p)));
            high / low.max(1e-6)
        };
        let still = render_of(&t);
        t.params.set(index::MACRO_MOTION, 1.0);
        let moving = render_of(&t);
        let (m, h) = (spread_of(&moving[12_000..]), spread_of(&still[12_000..]));
        assert!(m > h * 1.1, "{m} against {h}");
    }

    fn render_of(t: &Track) -> Vec<f32> {
        let mut r = renderer(&song(vec![t.clone()]));
        r.play_from(0);
        run(&mut r, 48_000).0
    }

    fn drums(id: u32, hits: &[(u64, DrumSound, u64)]) -> Track {
        let mut t = Track::new(TrackId(id), "Drums", TrackKind::Drums);
        t.notes = hits
            .iter()
            .map(|&(note, sound, start)| Note {
                id: NoteId(note),
                pitch: sound.pitch(),
                start,
                len: 240,
                strength: 0.8,
            })
            .collect();
        t
    }

    #[test]
    fn a_drum_track_sounds_on_its_exact_frame_and_rings_past_its_note() {
        let mut r = renderer(&song(vec![drums(1, &[(1, DrumSound::Kick, TICKS_PER_BEAT)])]));
        r.play_from(0);
        let (l, _) = run(&mut r, 48_000);
        assert_eq!(first_sound(&l).map(|f| f.abs_diff(24_000) <= 1), Some(true));
        assert!(peak(&l[24_000 + 6_000 + 500..]) > 0.0, "still ringing after its note's 240 ticks");
    }

    #[test]
    fn a_closed_hat_chokes_an_open_hat_on_the_same_track_only() {
        let open = (1, DrumSound::OpenHat, 0);
        let closed = (2, DrumSound::ClosedHat, TICKS_PER_BEAT);
        let mut quiet_closed = drums(1, &[open, closed]);
        quiet_closed.params.set(index::CLOSED_HAT_LEVEL, 0.0);
        let mut r = renderer(&song(vec![quiet_closed]));
        r.play_from(0);
        let (l, _) = run(&mut r, 24_000 + 480);
        assert!(peak(&l[20_000..24_000]) > 0.0, "ringing before");
        assert_eq!(peak(&l[24_000 + 242..]), 0.0, "cut after");

        let mut other_track = drums(2, &[closed]);
        other_track.params.set(index::CLOSED_HAT_LEVEL, 0.0);
        let mut r = renderer(&song(vec![drums(1, &[open]), other_track]));
        r.play_from(0);
        let (l, _) = run(&mut r, 24_000 + 480);
        assert!(peak(&l[24_000 + 240..]) > 0.0, "another track's hat leaves it alone");
    }

    #[test]
    fn a_stray_pitch_on_a_drum_track_is_silent() {
        let mut t = drums(1, &[]);
        t.notes.push(Note { id: NoteId(1), pitch: 60, start: 0, len: 960, strength: 1.0 });
        let mut r = renderer(&song(vec![t]));
        r.play_from(0);
        assert_eq!(peak(&run(&mut r, 4_800).0), 0.0);
    }

    #[test]
    fn a_deleted_drum_track_fades_out_quickly() {
        let before = song(vec![drums(1, &[(1, DrumSound::OpenHat, 0)]), track(2, &[])]);
        let after = song(vec![track(2, &[])]);
        let mut r = renderer(&before);
        r.play_from(0);
        run(&mut r, 1_000);
        let both = [TrackId(1), TrackId(2)];
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&after, RATE)), &both)));
        run(&mut r, 480);
        assert!(r.is_silent());
    }

    /// Reopening another project can give a track id a different kind.
    #[test]
    fn a_track_id_can_change_kind() {
        let before = song(vec![track(1, &[(1, 60, 0, TICKS_PER_BAR * 4)])]);
        let after = song(vec![drums(1, &[(2, DrumSound::Kick, TICKS_PER_BEAT)])]);
        let mut r = renderer(&before);
        r.play_from(0);
        run(&mut r, 100);
        drop(r.install(SongUpdate::prepare(Arc::new(compile(&after, RATE)), &[TrackId(1)])));
        assert_eq!(r.track_kind(TrackId(1)), Some(TrackKind::Drums));
        r.play_from(0);
        let (l, _) = run(&mut r, 24_100);
        assert!(peak(&l[..24_000]) == 0.0 && peak(&l[24_000..]) > 0.0);
    }
}
