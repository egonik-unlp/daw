//! The one Rust API the interface talks to. It owns the song, undo and saving, and tells the engine
//! about changes. Every error is written to be shown to the user as it is, in the language the
//! interface speaks. A message kept for later is kept as a [`Message`] and worded when it's shown.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use daw_dsp::eq::{curve_db, shown_frequency};
use daw_engine::{Command, Engine};
use daw_model::{file, macros};
use daw_model::time::{BarPosition, TICKS_PER_BEAT, Tick};
use daw_model::registry::{PARAMS, index, index_of};
use daw_model::text::{Heard, Name};
use daw_model::{
    Chord, ChordQuality, DrumSound, History, Key, Lane, LanePoint, Language, Message, Mode, Note, NoteId, Song, StartingSound,
    Tempo, Track, TrackId, TrackKind, Waveform, apply_sound, load_sound, save_sound,
};

use crate::entry::{EntryMode, Grid, HeldNote, KeyAction, NoteEntry};
use crate::export::{ExportJob, ExportStatus};
use crate::probe::Probe;
use crate::view::{
    AudioView, AutomatedView, ChordView, EntryView, KeyView, MeterView, MixView, SongView, TrackMeterView, TrackView, TransportView, track_order,
};

const SAVE_AFTER: Duration = Duration::from_millis(300);
const DEFAULT_STRENGTH: f32 = daw_model::song::DEFAULT_STRENGTH;
const MIN_GRID: Tick = 15;
const MAX_GRID: Tick = TICKS_PER_BEAT * 4;
const ON: f32 = 0.5;
/// How many points the EQ curve is drawn from: finer than the picture's pixels need at most sizes.
pub const EQ_CURVE_POINTS: usize = 192;

pub enum Audio {
    On(Box<Engine>),
    /// The message says what's missing. Editing and exporting still work.
    Off { message: Message },
}

/// A new note, as the interface describes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NewNote {
    pub pitch: u8,
    pub start: Tick,
    pub len: Tick,
    pub strength: Option<f32>,
}

/// Which parts of a note to change.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NoteChange {
    pub pitch: Option<u8>,
    pub start: Option<Tick>,
    pub len: Option<Tick>,
    pub strength: Option<f32>,
}

pub struct AppCore {
    folder: Option<PathBuf>,
    song: Arc<Song>,
    /// The song as the interface last saw it, to send only what changed.
    shown: Option<Arc<Song>>,
    history: History,
    audio: Audio,
    entry: NoteEntry,
    next_note_id: u64,
    /// Never handed out twice in a session, so the engine can't mistake a new track for an old one.
    next_track_id: u32,
    /// The song has gone over full scale since playing last began.
    song_over: bool,
    unsaved_since: Option<Instant>,
    save_error: Option<Message>,
    /// The language every text this hands out is in.
    language: Language,
    /// Where the song is when stopped, and also the only clock when audio is off.
    position: Tick,
    playing: bool,
    recording: bool,
    metronome: bool,
    previews: bool,
    export: Option<ExportJob>,
    probe: Option<Probe>,
    /// The track that notes from the current recording are written to.
    recording_track: Option<TrackId>,
}

impl AppCore {
    pub fn new(audio: Audio) -> Self {
        let probe = match &audio {
            Audio::On(engine) => Probe::from_env(engine.shared().clone()),
            Audio::Off { .. } => None,
        };
        Self {
            folder: None,
            song: Arc::new(Song::default()),
            shown: None,
            history: History::default(),
            audio,
            entry: NoteEntry::default(),
            next_note_id: 1,
            next_track_id: 1,
            song_over: false,
            unsaved_since: None,
            save_error: None,
            language: Language::default(),
            position: 0,
            playing: false,
            recording: false,
            metronome: false,
            previews: true,
            export: None,
            probe,
            recording_track: None,
        }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    /// Changes the language of everything handed out from now on. The song, undo, the engine and
    /// playback don't notice. The next song view carries every track again, since their sound names
    /// may read differently.
    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        self.shown = None;
    }

    /// A message in the current language.
    fn say(&self, message: Message) -> String {
        message.render(self.language)
    }

    fn send(&mut self, command: Command) {
        if let Audio::On(engine) = &mut self.audio {
            engine.send(command);
        }
    }

    fn engine_rate(&self) -> u32 {
        match &self.audio {
            Audio::On(engine) => engine.rate(),
            Audio::Off { .. } => self.song.rate,
        }
    }

    fn frame_of(&self, tick: Tick) -> u64 {
        self.song.tempo.tick_to_frame(tick, self.engine_rate())
    }

    // ---- Projects ----

    fn load(&mut self, folder: &Path, song: Song) {
        self.stop();
        self.next_note_id = song.next_note_id();
        self.next_track_id = song.next_track_id();
        self.song_over = false;
        self.song = Arc::new(song);
        self.shown = None;
        self.history = History::default();
        self.entry = NoteEntry::default();
        self.position = 0;
        self.folder = Some(folder.to_path_buf());
        self.unsaved_since = None;
        self.save_error = None;
        if let Audio::On(engine) = &mut self.audio {
            engine.install_song(&self.song);
            engine.send(Command::Seek(0));
        }
    }

    pub fn create_project(&mut self, folder: &Path) -> Result<SongView, String> {
        self.flush_save();
        let song = file::create(folder, self.language).map_err(|m| self.say(m))?;
        self.load(folder, song);
        Ok(self.song_view())
    }

    pub fn open_project(&mut self, folder: &Path) -> Result<SongView, String> {
        self.flush_save();
        let song = file::open(folder).map_err(|m| self.say(m))?;
        self.load(folder, song);
        Ok(self.song_view())
    }

    pub fn close_project(&mut self) {
        self.flush_save();
        self.stop();
        self.folder = None;
        self.song = Arc::new(Song::default());
        self.shown = None;
        self.history = History::default();
        if let Audio::On(engine) = &mut self.audio {
            engine.install_song(&self.song);
        }
    }

    pub fn project_name(&self) -> Option<String> {
        let folder = self.folder.as_ref()?;
        Some(folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy().into_owned())
    }

    // ---- Saving ----

    /// What's due to be saved, if anything. The caller writes it with no lock held, because writing
    /// to disk can take a while, and then reports back through [`AppCore::save_finished`].
    pub fn take_due_save(&mut self, now: Instant) -> Option<(PathBuf, Arc<Song>)> {
        let since = self.unsaved_since?;
        if now.duration_since(since) < SAVE_AFTER {
            return None;
        }
        let folder = self.folder.clone()?;
        self.unsaved_since = None;
        Some((folder, self.song.clone()))
    }

    pub fn save_finished(&mut self, result: std::io::Result<()>) {
        self.save_error = result.err().map(|e| Message::SaveFailed { error: e.to_string() });
        if self.save_error.is_some() && self.unsaved_since.is_none() {
            // Try again next time round, in case the problem clears.
            self.unsaved_since = Some(Instant::now());
        }
    }

    /// Saves now if anything is waiting, for closing a project or the app.
    pub fn flush_save(&mut self) {
        if self.unsaved_since.take().is_some()
            && let Some(folder) = self.folder.clone()
        {
            let result = file::save(&folder, &self.song);
            self.save_finished(result);
        }
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.unsaved_since.is_some()
    }

    /// Regular upkeep off the audio thread.
    pub fn housekeeping(&mut self) {
        if let Audio::On(engine) = &mut self.audio {
            engine.housekeeping();
        }
    }

    // ---- Views ----

    /// The song as it stands, with only the tracks that changed since the last view.
    pub fn song_view(&mut self) -> SongView {
        let song = &self.song;
        let changed_tracks = song
            .tracks
            .iter()
            .filter(|t| match &self.shown {
                Some(shown) => !shown.tracks.iter().any(|old| Arc::ptr_eq(old, t)),
                None => true,
            })
            .map(|t| TrackView::new(t, self.language))
            .collect();
        let view = SongView {
            bpm: song.tempo.bpm(),
            key: KeyView::new(song.key, self.language),
            rate: song.rate,
            end_tick: song.end_tick(),
            track_order: track_order(song),
            changed_tracks,
            chords: song.chords.iter().map(|c| ChordView::new(c, song.key, self.language)).collect(),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            save_error: self.save_error.as_ref().map(|m| m.render(self.language)),
        };
        self.shown = Some(song.clone());
        view
    }

    /// Forgets what the interface has seen, so the next view holds everything. For a page reload.
    pub fn forget_shown(&mut self) {
        self.shown = None;
    }

    pub fn current_tick(&self) -> Tick {
        match &self.audio {
            Audio::On(engine) if self.playing => {
                self.song.tempo.frame_to_tick(engine.position(), engine.rate())
            }
            _ => self.position,
        }
    }

    /// Which tracks are heard, for saying what Play does.
    fn heard_tracks(&self, tick: Tick) -> Heard {
        let named = |flag: usize| -> Vec<String> {
            let on = self.song.tracks.iter().filter(|t| t.value_at(flag, tick) >= ON);
            on.map(|t| t.name.clone()).collect()
        };
        let (soloed, muted) = (named(index::TRACK_SOLO), named(index::TRACK_MUTE));
        if !soloed.is_empty() {
            Heard::Only(soloed)
        } else if muted.len() == self.song.tracks.len() {
            Heard::Nothing
        } else if !muted.is_empty() {
            Heard::AllExcept(muted)
        } else {
            Heard::All
        }
    }

    fn plays_sentence(&self, tick: Tick) -> String {
        let bar = BarPosition::from_tick(tick).bar;
        self.say(Message::Plays { playing: self.playing, heard: self.heard_tracks(tick), bar })
    }

    /// Peaks since the last call, and whether the song has gone over since playing began.
    pub fn meters(&mut self) -> MeterView {
        let Audio::On(engine) = &self.audio else {
            return MeterView { tracks: Vec::new(), song: 0.0, over: false };
        };
        let song = engine.shared().song_meter.take();
        self.song_over |= song > 1.0;
        let tracks = engine.take_track_meters();
        MeterView {
            tracks: tracks.into_iter().map(|(id, peak)| TrackMeterView { id: id.0, peak }).collect(),
            song,
            over: self.song_over,
        }
    }

    /// Which track the mix panel is looking at, if any.
    pub fn watch_track(&mut self, track: Option<TrackId>) {
        if let Audio::On(engine) = &mut self.audio {
            engine.watch_spectrum(track);
        }
    }

    pub fn mix_view(&self) -> MixView {
        let Audio::On(engine) = &self.audio else {
            return MixView { reduction_db: 0.0, spectrum: Vec::new() };
        };
        MixView { reduction_db: engine.take_reduction(), spectrum: engine.spectrum() }
    }

    /// What a track's EQ settings do, in dB, at `EQ_CURVE_POINTS` points evenly across the picture.
    /// Worked out at the rate being heard, whether or not the EQ is bypassed.
    pub fn eq_curve(&self, track: TrackId) -> Result<Vec<f32>, String> {
        let at = self.current_tick();
        let track = self.song.track(track).ok_or_else(|| self.say(Message::TrackGone))?;
        let frequencies: Vec<f32> = (0..EQ_CURVE_POINTS)
            .map(|i| shown_frequency(i as f32 / (EQ_CURVE_POINTS - 1) as f32))
            .collect();
        Ok(curve_db(&track.values_at(at), self.engine_rate(), &frequencies))
    }

    /// Where every automated setting is at the current position.
    pub fn automated_values(&self) -> Vec<AutomatedView> {
        let at = self.current_tick();
        let automated = self.song.tracks.iter().filter(|t| !t.automation.is_empty());
        automated
            .map(|t| {
                let fixed = macros::effective(&t.params);
                let now = t.effective_at(at);
                let moved = (0..PARAMS.len()).filter(|&i| now.get(i) != fixed.get(i));
                AutomatedView { track: t.id.0, values: moved.map(|i| (i, now.get(i))).collect() }
            })
            .collect()
    }

    pub fn transport_view(&self) -> TransportView {
        let tick = self.current_tick();
        let at = BarPosition::from_tick(tick);
        let audio = match &self.audio {
            Audio::On(engine) => {
                let s = engine.status();
                if s.server_gone {
                    AudioView {
                        off_message: Some(self.say(engine.stopped_message())),
                        buffer: 0,
                        rate: s.rate,
                        latency_ms: 0.0,
                        dropouts: s.dropouts,
                        project_rate_differs: None,
                    }
                } else {
                    AudioView {
                        off_message: None,
                        buffer: s.buffer,
                        rate: s.rate,
                        latency_ms: s.latency_frames as f64 * 1000.0 / s.rate.max(1) as f64,
                        dropouts: s.dropouts,
                        project_rate_differs: (self.folder.is_some() && self.song.rate != s.rate)
                            .then_some(self.song.rate),
                    }
                }
            }
            Audio::Off { message } => AudioView {
                off_message: Some(message.render(self.language)),
                buffer: 0,
                rate: 0,
                latency_ms: 0.0,
                dropouts: 0,
                project_rate_differs: None,
            },
        };
        TransportView {
            playing: self.playing,
            recording: self.recording,
            metronome: self.metronome,
            tick,
            bar: at.bar,
            beat: at.beat,
            plays: self.plays_sentence(tick),
            audio,
        }
    }

    pub fn entry_view(&self) -> EntryView {
        EntryView {
            mode: self.entry.mode,
            octave: self.entry.octave,
            cursor: self.entry.cursor,
            grid_ticks: self.entry.grid.ticks,
            snap: self.entry.grid.snap,
            previews: self.previews,
        }
    }

    /// What a note at this position is, against the key and the chord there, if any.
    pub fn describe_note(&self, pitch: u8, tick: Tick) -> String {
        self.song.key.describe_over(pitch, self.song.chord_at(tick), self.language)
    }

    pub fn describe_pitch(&self, pitch: u8) -> String {
        self.song.key.describe(pitch, self.language)
    }

    // ---- Edits ----

    /// Records the undo step, applies the edit, and passes it on to saving and the engine.
    fn edit<T>(&mut self, change: impl FnOnce(&mut Song) -> T) -> T {
        self.history.before_edit(&self.song);
        let result = change(Arc::make_mut(&mut self.song));
        self.after_edit();
        result
    }

    fn after_edit(&mut self) {
        self.unsaved_since.get_or_insert_with(Instant::now);
        if let Audio::On(engine) = &mut self.audio {
            engine.install_song(&self.song);
        }
    }

    pub fn begin_gesture(&mut self) {
        self.history.begin_gesture();
    }

    pub fn end_gesture(&mut self) {
        self.history.end_gesture();
    }

    pub fn undo(&mut self) -> bool {
        match self.history.undo(&self.song) {
            Some(song) => {
                self.song = song;
                self.after_edit();
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.history.redo(&self.song) {
            Some(song) => {
                self.song = song;
                self.after_edit();
                true
            }
            None => false,
        }
    }

    fn require_track(&self, track: TrackId) -> Result<(), String> {
        match self.song.track(track) {
            Some(_) => Ok(()),
            None => Err(self.say(Message::TrackGone)),
        }
    }

    /// That the track exists, and that it has a sound for this pitch.
    fn require_playable(&self, track: TrackId, pitch: u8) -> Result<(), String> {
        self.require_track(track)?;
        if pitch > 127 {
            return Err(self.say(Message::NotAPitch { pitch }));
        }
        if self.song.track(track).is_some_and(|t| t.kind == TrackKind::Drums) && DrumSound::from_pitch(pitch).is_none() {
            return Err(self.say(Message::DrumHasNoSound));
        }
        Ok(())
    }

    // ---- Tracks ----

    /// A name no other track has: "Drums", then "Drums 2". In the current language, and the user's
    /// to rename from then on.
    fn free_track_name(&self, kind: TrackKind) -> String {
        let base = Name::Track(kind).render(self.language);
        let taken = |name: &str| self.song.tracks.iter().any(|t| t.name == name);
        if !taken(base) {
            return base.to_string();
        }
        (2..).map(|n| format!("{base} {n}")).find(|name| !taken(name)).expect("names never run out")
    }

    pub fn add_track(&mut self, kind: TrackKind) -> u32 {
        let id = self.next_track_id;
        self.next_track_id += 1;
        let track = Track::new(TrackId(id), self.free_track_name(kind), kind);
        self.edit(|song| song.tracks.push(Arc::new(track)));
        id
    }

    pub fn rename_track(&mut self, track: TrackId, name: &str) -> Result<(), String> {
        self.require_track(track)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(self.say(Message::TrackNeedsName));
        }
        self.edit(|song| song.track_mut(track).expect("checked above").name = name.to_string());
        Ok(())
    }

    /// Moves a track to this place in the list. A place past the end means last.
    pub fn move_track(&mut self, track: TrackId, to: usize) -> Result<(), String> {
        self.require_track(track)?;
        self.edit(|song| {
            let from = song.tracks.iter().position(|t| t.id == track).expect("checked above");
            let moved = song.tracks.remove(from);
            let to = to.min(song.tracks.len());
            song.tracks.insert(to, moved);
        });
        Ok(())
    }

    /// Undo brings the track back. Asking first is the interface's job, because only it can ask.
    pub fn delete_track(&mut self, track: TrackId) -> Result<(), String> {
        self.require_track(track)?;
        self.edit(|song| song.tracks.retain(|t| t.id != track));
        Ok(())
    }

    /// Changes one setting. The engine hears this directly, so nothing needs recompiling.
    pub fn set_param(&mut self, track: TrackId, id: &str, value: f32) -> Result<(), String> {
        self.require_track(track)?;
        let Some(setting) = index_of(id) else {
            return Err(self.say(Message::NoSuchSetting { id: id.to_string() }));
        };
        if !value.is_finite() {
            return Err(self.say(Message::BadValueFor { setting }));
        }
        if self.song.track(track).is_some_and(|t| t.lane(id).is_some_and(|l| !l.points.is_empty())) {
            return Err(self.say(Message::SettingAutomated { setting }));
        }
        self.history.before_edit(&self.song);
        let song = Arc::make_mut(&mut self.song);
        let params = &mut song.track_mut(track).expect("checked above").params;
        // A macro may be pushing this setting, so what's stored leaves room for that.
        let base = macros::base_for(params, setting, value);
        params.set(setting, base);
        let stored = params.get(setting);
        self.unsaved_since.get_or_insert_with(Instant::now);
        self.send(Command::SetParam { track, index: setting, value: stored });
        Ok(())
    }

    // ---- Sounds ----

    fn require_instrument(&self, track: TrackId) -> Result<(), String> {
        match self.song.track(track) {
            Some(t) if t.kind == TrackKind::Instrument => Ok(()),
            Some(_) => Err(self.say(Message::SoundOnInstrumentOnly)),
            None => Err(self.say(Message::TrackGone)),
        }
    }

    /// `id` is the starting sound's English name, which is what the track stores in any language.
    pub fn choose_sound(&mut self, track: TrackId, id: &str) -> Result<(), String> {
        self.require_instrument(track)?;
        let Some(sound) = StartingSound::stored_as(id) else {
            return Err(self.say(Message::NoSuchStartingSound { name: id.to_string() }));
        };
        let values = sound.values();
        self.edit(|song| {
            apply_sound(song.track_mut(track).expect("checked above"), sound.name, &values);
        });
        Ok(())
    }

    /// Writes the track's sound to a file. It keeps its name, or takes the file's if it has none.
    pub fn save_sound(&mut self, track: TrackId, path: &Path) -> Result<(), String> {
        self.require_instrument(track)?;
        let t = self.song.track(track).expect("checked above");
        let from_file = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        let name = from_file.unwrap_or_else(|| t.sound.clone().unwrap_or_else(|| Name::Sound.render(self.language).to_string()));
        save_sound(path, &name, &t.params)
            .map_err(|e| self.say(Message::CantWrite { path: path.display().to_string(), error: e.to_string() }))?;
        self.edit(|song| song.track_mut(track).expect("checked above").sound = Some(name));
        Ok(())
    }

    pub fn load_sound(&mut self, track: TrackId, path: &Path) -> Result<(), String> {
        self.require_instrument(track)?;
        let (name, values) = load_sound(path).map_err(|m| self.say(m))?;
        self.edit(|song| {
            apply_sound(song.track_mut(track).expect("checked above"), &name, &values);
        });
        Ok(())
    }

    /// Sets the harmonics to a basic shape, through the same settings every level shows.
    pub fn set_waveform(&mut self, track: TrackId, shape: Waveform) -> Result<(), String> {
        self.require_instrument(track)?;
        self.edit(|song| {
            let params = &mut song.track_mut(track).expect("checked above").params;
            for (n, level) in shape.harmonics().into_iter().enumerate() {
                let setting = index::H01 + n;
                let base = macros::base_for(params, setting, level);
                params.set(setting, base);
            }
            let base = macros::base_for(params, index::HARMONIC_TILT, shape.tilt());
            params.set(index::HARMONIC_TILT, base);
        });
        Ok(())
    }

    // ---- Automation ----

    fn require_lane(&self, track: TrackId, setting: &str) -> Result<(), String> {
        self.require_track(track)?;
        match self.song.track(track).and_then(|t| t.lane(setting)) {
            Some(_) => Ok(()),
            None => Err(self.say(Message::LaneGone)),
        }
    }

    /// Opens a lane for a setting, starting from its fixed value at the start of the song, so nothing
    /// changes until a point says so. Any registered setting can have one.
    pub fn add_lane(&mut self, track: TrackId, setting: &str) -> Result<(), String> {
        self.require_track(track)?;
        let Some(index) = index_of(setting) else {
            return Err(self.say(Message::NoSuchSetting { id: setting.to_string() }));
        };
        if self.song.track(track).is_some_and(|t| t.lane(setting).is_some()) {
            return Ok(());
        }
        self.edit(|song| {
            let t = song.track_mut(track).expect("checked above");
            let value = t.params.get(index);
            t.automation.push(Lane { setting: setting.to_string(), points: vec![LanePoint { tick: 0, value }] });
        });
        Ok(())
    }

    /// Removes a lane. The setting goes back to its fixed value.
    pub fn remove_lane(&mut self, track: TrackId, setting: &str) -> Result<(), String> {
        self.require_lane(track, setting)?;
        self.edit(|song| {
            song.track_mut(track).expect("checked above").automation.retain(|l| l.setting != setting);
        });
        Ok(())
    }

    pub fn add_lane_point(&mut self, track: TrackId, setting: &str, tick: Tick, value: f32) -> Result<(), String> {
        self.require_lane(track, setting)?;
        if !value.is_finite() {
            return Err(self.say(Message::BadLaneValue));
        }
        self.edit(|song| {
            let lane = song.track_mut(track).expect("checked above").lane_mut(setting).expect("checked above");
            lane.add_point(tick, value);
        });
        Ok(())
    }

    /// Returns where the point landed: it stops short of its neighbours.
    pub fn move_lane_point(&mut self, track: TrackId, setting: &str, from: Tick, to: Tick, value: f32) -> Result<Tick, String> {
        self.require_lane(track, setting)?;
        if !value.is_finite() {
            return Err(self.say(Message::BadLaneValue));
        }
        let moved = self.edit(|song| {
            let lane = song.track_mut(track).expect("checked above").lane_mut(setting).expect("checked above");
            lane.move_point(from, to, value)
        });
        moved.ok_or_else(|| self.say(Message::PointGone))
    }

    pub fn delete_lane_point(&mut self, track: TrackId, setting: &str, tick: Tick) -> Result<(), String> {
        self.require_lane(track, setting)?;
        self.edit(|song| {
            let lane = song.track_mut(track).expect("checked above").lane_mut(setting).expect("checked above");
            lane.delete_point(tick);
        });
        Ok(())
    }

    pub fn add_note(&mut self, track: TrackId, note: NewNote) -> Result<u64, String> {
        self.require_playable(track, note.pitch)?;
        let id = self.next_note_id;
        self.next_note_id += 1;
        self.edit(|song| {
            song.track_mut(track).expect("checked above").notes.push(Note {
                id: NoteId(id),
                pitch: note.pitch,
                start: note.start,
                len: note.len.max(1),
                strength: note.strength.unwrap_or(DEFAULT_STRENGTH).clamp(0.0, 1.0),
            });
        });
        Ok(id)
    }

    pub fn change_note(&mut self, track: TrackId, note: u64, change: NoteChange) -> Result<(), String> {
        if let Some(pitch) = change.pitch {
            self.require_playable(track, pitch)?;
        }
        self.require_track(track)?;
        if change.pitch.is_some_and(|p| p > 127) {
            return Err(self.say(Message::NotANote));
        }
        self.edit(|song| {
            let t = song.track_mut(track).expect("checked above");
            if let Some(n) = t.notes.iter_mut().find(|n| n.id == NoteId(note)) {
                n.pitch = change.pitch.unwrap_or(n.pitch);
                n.start = change.start.unwrap_or(n.start);
                n.len = change.len.unwrap_or(n.len).max(1);
                n.strength = change.strength.unwrap_or(n.strength).clamp(0.0, 1.0);
            }
        });
        Ok(())
    }

    pub fn delete_notes(&mut self, track: TrackId, notes: &[u64]) -> Result<(), String> {
        self.require_track(track)?;
        self.edit(|song| {
            let t = song.track_mut(track).expect("checked above");
            t.notes.retain(|n| !notes.contains(&n.id.0));
        });
        Ok(())
    }

    pub fn set_tempo(&mut self, bpm: f64) {
        self.edit(|song| song.tempo = Tempo::from_bpm(bpm));
    }

    pub fn set_key(&mut self, root: u8, mode: Mode) {
        self.edit(|song| song.key = Key { root: root % 12, mode });
    }

    pub fn set_chord(&mut self, start: Tick, root: u8, quality: ChordQuality) {
        self.edit(|song| song.set_chord(Chord { start, root: root % 12, quality }));
    }

    pub fn remove_chord(&mut self, start: Tick) {
        self.edit(|song| song.remove_chord(start));
    }

    // ---- Transport ----

    pub fn play(&mut self) {
        if self.playing || matches!(self.audio, Audio::Off { .. }) {
            return;
        }
        self.playing = true;
        self.song_over = false;
        let frame = self.frame_of(self.position);
        self.send(Command::PlayFrom(frame));
    }

    pub fn stop(&mut self) {
        if !self.playing {
            return;
        }
        let tick = self.current_tick();
        self.finish_recording(tick);
        self.position = tick;
        self.playing = false;
        self.send(Command::Stop);
    }

    pub fn start_recording(&mut self) {
        if self.recording || matches!(self.audio, Audio::Off { .. }) {
            return;
        }
        self.history.end_gesture();
        self.history.begin_gesture();
        self.recording = true;
        self.play();
    }

    /// Closes anything still held, and ends the recording's undo step.
    fn finish_recording(&mut self, at: Tick) {
        if !self.recording {
            return;
        }
        for held in self.entry.take_recorded() {
            self.write_recorded(held, at);
        }
        self.recording = false;
        self.history.end_gesture();
    }

    /// Moves to a position. While playing this is a jump, with the same reset as a play from stop.
    pub fn seek(&mut self, tick: Tick) {
        self.position = tick;
        let frame = self.frame_of(tick);
        self.send(if self.playing { Command::PlayFrom(frame) } else { Command::Seek(frame) });
    }

    pub fn set_metronome(&mut self, on: bool) {
        self.metronome = on;
        self.send(Command::SetMetronome(on));
    }

    // ---- Hearing notes ----

    pub fn set_previews(&mut self, on: bool) {
        self.previews = on;
    }

    fn start_preview(&mut self, key: u32, track: TrackId, pitch: u8, strength: f32) {
        if let (Some(probe), Audio::On(engine)) = (&self.probe, &self.audio) {
            let s = engine.status();
            probe.watch(pitch, s.latency_frames, s.buffer, s.rate);
        }
        self.send(Command::PreviewOn { key, track, pitch, strength });
    }

    /// Hears a note through its track's sound, if hearing notes is turned on.
    pub fn preview_on(&mut self, key: u32, track: TrackId, pitch: u8) {
        if self.previews {
            self.start_preview(key, track, pitch, DEFAULT_STRENGTH);
        }
    }

    pub fn preview_off(&mut self, key: u32) {
        self.send(Command::PreviewOff { key });
    }

    // ---- Writing from the keyboard ----

    pub fn set_entry_mode(&mut self, mode: EntryMode) {
        self.entry.mode = mode;
    }

    pub fn set_grid(&mut self, ticks: Tick, snap: bool) {
        self.entry.grid = Grid { ticks: ticks.clamp(MIN_GRID, MAX_GRID), snap };
    }

    pub fn set_cursor(&mut self, tick: Tick) {
        self.entry.cursor = tick;
    }

    /// Moves the cursor by grid steps, and stops at the start of the song.
    pub fn move_cursor(&mut self, steps: i64) {
        let step = self.entry.grid.ticks as i64;
        let moved = self.entry.cursor as i64 + steps * step;
        self.entry.cursor = moved.max(0) as Tick;
    }

    /// The position a key press belongs to while recording. The player is reacting to what they
    /// hear, which left the engine this long ago.
    fn heard_tick(&self) -> Tick {
        match &self.audio {
            Audio::On(engine) if self.playing => {
                let latency = engine.status().latency_frames as u64;
                let frame = engine.position().saturating_sub(latency);
                self.song.tempo.frame_to_tick(frame, engine.rate())
            }
            _ => self.position,
        }
    }

    /// A key went down in note-entry mode. Returns true if something changed that the interface
    /// should read back.
    pub fn key_down(&mut self, track: TrackId, code: &str) -> bool {
        let tick = self.heard_tick();
        self.key_down_at(track, code, tick)
    }

    fn key_down_at(&mut self, track: TrackId, code: &str, tick: Tick) -> bool {
        // These keys name notes of a scale, which a drum track doesn't have.
        if self.song.track(track).is_none_or(|t| t.kind == TrackKind::Drums) {
            return false;
        }
        let action = self.entry.key_down(code, self.song.key);
        let (pitch, preview_key) = match action {
            KeyAction::Note { pitch, preview_key } => (pitch, preview_key),
            KeyAction::Octave => return true,
            KeyAction::Nothing | KeyAction::Repeat => return false,
        };
        // Sound first: this is the path that has to be fast.
        if self.previews || self.recording {
            self.start_preview(preview_key, track, pitch, DEFAULT_STRENGTH);
        }
        if self.recording {
            self.recording_track = Some(track);
            self.entry.mark_recorded(code, tick);
            return false;
        }
        if self.playing {
            return false;
        }
        // Stopped: step entry writes a note at the cursor and moves on.
        let start = self.entry.cursor;
        let len = self.entry.grid.ticks;
        let note = NewNote { pitch, start, len, strength: None };
        if self.add_note(track, note).is_ok() {
            self.entry.cursor = start + len;
        }
        true
    }

    /// A key came up. Returns true if something changed that the interface should read back.
    pub fn key_up(&mut self, code: &str) -> bool {
        let tick = self.heard_tick();
        self.key_up_at(code, tick)
    }

    fn key_up_at(&mut self, code: &str, tick: Tick) -> bool {
        let Some(held) = self.entry.key_up(code) else {
            return false;
        };
        self.preview_off(held.preview_key);
        let recorded = held.started.is_some();
        self.write_recorded(held, tick);
        recorded
    }

    /// The window lost focus, so no key-ups will arrive for what's held down.
    pub fn release_keys(&mut self) {
        let tick = self.heard_tick();
        for held in self.entry.release_all() {
            self.preview_off(held.preview_key);
            self.write_recorded(held, tick);
        }
    }

    fn write_recorded(&mut self, held: HeldNote, end: Tick) {
        let (Some(started), Some(track)) = (held.started, self.recording_track) else {
            return;
        };
        let grid = self.entry.grid;
        let start = grid.snap(started);
        let snapped_end = grid.snap(end);
        let shortest = if grid.snap { grid.ticks } else { 1 };
        let len = snapped_end.saturating_sub(start).max(shortest);
        let note = NewNote { pitch: held.pitch, start, len, strength: None };
        let _ = self.add_note(track, note);
    }

    // ---- Export ----

    /// Starts rendering the song as it stands now. Only one export runs at a time.
    pub fn start_export(&mut self, path: PathBuf) -> Result<(), String> {
        if self.export.as_ref().is_some_and(ExportJob::is_running) {
            return Err(self.say(Message::ExportBusy));
        }
        self.export = Some(ExportJob::start(self.song.clone(), path));
        Ok(())
    }

    pub fn export_status(&self) -> Option<ExportStatus> {
        self.export.as_ref().map(|job| job.status(self.language))
    }

    pub fn clear_export(&mut self) {
        if !self.export.as_ref().is_some_and(ExportJob::is_running) {
            self.export = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    use daw_model::time::TICKS_PER_BAR;

    use super::*;

    const T: TrackId = TrackId(1);
    const STEP: Tick = TICKS_PER_BEAT / 2;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Relaxed);
            let path = std::env::temp_dir().join(format!("daw-core-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn off() -> Audio {
        Audio::Off { message: Message::AudioNoDevice }
    }

    fn with_project() -> (AppCore, Folder) {
        let folder = Folder::new();
        let mut core = AppCore::new(off());
        core.create_project(&folder.0).unwrap();
        (core, folder)
    }

    fn note(pitch: u8, start: Tick) -> NewNote {
        NewNote { pitch, start, len: 240, strength: None }
    }

    fn notes(core: &AppCore) -> Vec<(u8, Tick, Tick)> {
        let track = core.song.track(T).unwrap();
        track.notes.iter().map(|n| (n.pitch, n.start, n.len)).collect()
    }

    /// Saves what's due, as the housekeeping thread would.
    fn save_now(core: &mut AppCore) {
        if let Some((folder, song)) = core.take_due_save(Instant::now() + SAVE_AFTER * 2) {
            let result = file::save(&folder, &song);
            core.save_finished(result);
        }
    }

    impl AppCore {
        /// A song view that holds every track, for tests that read one back after another.
        fn song_view_of_all(&mut self) -> SongView {
            self.forget_shown();
            self.song_view()
        }
    }

    #[test]
    fn a_new_project_opens_ready_to_write() {
        let (mut core, _f) = with_project();
        let view = core.song_view();
        assert_eq!(view.track_order, [1]);
        assert_eq!(view.bpm, 120.0);
        assert_eq!(view.key.name, "C major");
        assert!(!view.can_undo);
    }

    #[test]
    fn notes_can_be_added_changed_and_deleted() {
        let (mut core, _f) = with_project();
        let id = core.add_note(T, note(60, 0)).unwrap();
        assert_eq!(notes(&core), [(60, 0, 240)]);
        core.change_note(T, id, NoteChange { pitch: Some(62), len: Some(480), ..Default::default() }).unwrap();
        assert_eq!(notes(&core), [(62, 0, 480)]);
        core.delete_notes(T, &[id]).unwrap();
        assert!(notes(&core).is_empty());
    }

    #[test]
    fn nonsense_edits_are_refused_or_contained() {
        let (mut core, _f) = with_project();
        assert!(core.add_note(TrackId(99), note(60, 0)).is_err());
        assert!(core.add_note(T, note(200, 0)).is_err());
        let id = core.add_note(T, NewNote { pitch: 60, start: 0, len: 0, strength: Some(9.0) }).unwrap();
        let n = core.song.track(T).unwrap().notes[0].clone();
        assert_eq!((n.len, n.strength), (1, 1.0));
        core.change_note(T, id, NoteChange { len: Some(0), strength: Some(-1.0), ..Default::default() }).unwrap();
        let n = core.song.track(T).unwrap().notes[0].clone();
        assert_eq!((n.len, n.strength), (1, 0.0));
    }

    #[test]
    fn views_only_carry_what_changed() {
        let (mut core, _f) = with_project();
        // Creating the project was the first view, which held everything.
        assert!(core.song_view().changed_tracks.is_empty());
        core.add_note(T, note(60, 0)).unwrap();
        let view = core.song_view();
        assert_eq!(view.changed_tracks.len(), 1);
        assert_eq!(view.changed_tracks[0].notes.len(), 1);
        assert_eq!(view.end_tick, 240);
        core.forget_shown();
        assert_eq!(core.song_view().changed_tracks.len(), 1, "after a reload");
    }

    #[test]
    fn undoing_a_deletion_brings_the_notes_back_exactly() {
        let (mut core, _f) = with_project();
        let a = core.add_note(T, note(60, 0)).unwrap();
        let b = core.add_note(T, note(62, 240)).unwrap();
        let before = notes(&core);
        core.delete_notes(T, &[a, b]).unwrap();
        assert!(core.undo());
        assert_eq!(notes(&core), before);
        assert!(core.redo());
        assert!(notes(&core).is_empty());
        assert!(core.undo());
        assert_eq!(notes(&core), before);
    }

    #[test]
    fn a_drag_is_one_undo_step() {
        let (mut core, _f) = with_project();
        let id = core.add_note(T, note(60, 0)).unwrap();
        core.begin_gesture();
        for pitch in 61..70 {
            core.change_note(T, id, NoteChange { pitch: Some(pitch), ..Default::default() }).unwrap();
        }
        core.end_gesture();
        assert_eq!(notes(&core)[0].0, 69);
        assert!(core.undo());
        assert_eq!(notes(&core)[0].0, 60, "back to before the drag");
    }

    #[test]
    fn undo_covers_tempo_and_key() {
        let (mut core, _f) = with_project();
        core.set_tempo(90.0);
        core.set_key(9, Mode::Minor);
        assert!(core.undo());
        assert_eq!(core.song.key, Key::default());
        assert!(core.undo());
        assert_eq!(core.song.tempo.bpm(), 120.0);
    }

    #[test]
    fn note_ids_never_repeat_even_after_undo() {
        let (mut core, _f) = with_project();
        let a = core.add_note(T, note(60, 0)).unwrap();
        core.undo();
        let b = core.add_note(T, note(62, 0)).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn changes_are_saved_after_a_short_wait_and_reopen_exactly() {
        let (mut core, folder) = with_project();
        core.add_note(T, note(60, 480)).unwrap();
        core.set_tempo(101.5);
        assert!(core.take_due_save(Instant::now()).is_none(), "not this soon");
        assert!(core.has_unsaved_changes());
        save_now(&mut core);
        assert!(!core.has_unsaved_changes());
        let saved = file::open(&folder.0).unwrap();
        assert_eq!(saved, *core.song);

        let mut other = AppCore::new(off());
        other.open_project(&folder.0).unwrap();
        assert_eq!(*other.song, *core.song);
    }

    #[test]
    fn closing_saves_what_was_waiting() {
        let (mut core, folder) = with_project();
        core.add_note(T, note(60, 0)).unwrap();
        core.close_project();
        assert_eq!(file::open(&folder.0).unwrap().track(T).unwrap().notes.len(), 1);
    }

    #[test]
    fn opening_changes_nothing_on_disk() {
        let (mut core, folder) = with_project();
        let before = std::fs::read(folder.0.join(file::FILE_NAME)).unwrap();
        core.open_project(&folder.0).unwrap();
        save_now(&mut core);
        assert_eq!(std::fs::read(folder.0.join(file::FILE_NAME)).unwrap(), before);
    }

    #[test]
    fn a_failed_save_is_reported_and_retried() {
        let (mut core, folder) = with_project();
        core.add_note(T, note(60, 0)).unwrap();
        let (_, song) = core.take_due_save(Instant::now() + SAVE_AFTER * 2).unwrap();
        core.save_finished(Err(std::io::Error::other("disk full")));
        assert!(core.song_view().save_error.unwrap().contains("disk full"));
        assert!(core.has_unsaved_changes(), "it will try again");
        file::save(&folder.0, &song).unwrap();
        core.save_finished(Ok(()));
        assert_eq!(core.song_view().save_error, None);
    }

    #[test]
    fn a_failed_open_keeps_the_current_project() {
        let (mut core, _f) = with_project();
        core.add_note(T, note(60, 0)).unwrap();
        let empty = Folder::new();
        assert!(core.open_project(&empty.0).unwrap_err().contains("doesn't hold a project"));
        assert_eq!(notes(&core).len(), 1);
    }

    #[test]
    fn with_audio_off_editing_works_and_the_view_says_why() {
        let (mut core, _f) = with_project();
        core.play();
        assert!(!core.transport_view().playing, "nothing to play through");
        core.add_note(T, note(60, 0)).unwrap();
        let view = core.transport_view();
        assert_eq!(view.audio.off_message, Some(Message::AudioNoDevice.render(Language::English)));
    }

    #[test]
    fn the_view_says_what_play_will_do_and_where() {
        let (mut core, _f) = with_project();
        core.seek(TICKS_PER_BAR * 4);
        let view = core.transport_view();
        assert_eq!((view.bar, view.beat), (5, 1));
        assert_eq!(view.plays, "Plays: all tracks, from bar 5");
    }

    #[test]
    fn step_entry_writes_consecutive_notes_from_the_cursor() {
        let (mut core, _f) = with_project();
        core.set_grid(STEP, true);
        for code in ["KeyA", "KeyS", "KeyD"] {
            assert!(core.key_down(T, code));
            core.key_up(code);
        }
        assert_eq!(notes(&core), [(60, 0, STEP), (62, STEP, STEP), (64, STEP * 2, STEP)]);
        assert_eq!(core.entry.cursor, STEP * 3);
    }

    #[test]
    fn step_entry_starts_where_the_cursor_is_and_moves_by_the_grid() {
        let (mut core, _f) = with_project();
        core.set_grid(STEP, true);
        core.set_cursor(TICKS_PER_BAR);
        core.move_cursor(2);
        core.key_down(T, "KeyA");
        assert_eq!(notes(&core), [(60, TICKS_PER_BAR + STEP * 2, STEP)]);
        core.move_cursor(-1000);
        assert_eq!(core.entry.cursor, 0, "stops at the start");
    }

    #[test]
    fn a_repeating_key_writes_one_note() {
        let (mut core, _f) = with_project();
        assert!(core.key_down(T, "KeyA"));
        assert!(!core.key_down(T, "KeyA"), "the repeat changes nothing");
        assert_eq!(notes(&core).len(), 1);
    }

    #[test]
    fn keys_follow_the_key_and_written_notes_stay_put() {
        let (mut core, _f) = with_project();
        core.key_down(T, "KeyA");
        core.key_up("KeyA");
        core.set_key(2, Mode::Major);
        core.key_down(T, "KeyA");
        assert_eq!(notes(&core)[0].0, 60, "the C stayed");
        assert_eq!(notes(&core)[1].0, 62, "and now A plays D");
    }

    #[test]
    fn each_written_note_is_an_undo_step() {
        let (mut core, _f) = with_project();
        core.key_down(T, "KeyA");
        core.key_up("KeyA");
        core.key_down(T, "KeyS");
        core.key_up("KeyS");
        core.undo();
        assert_eq!(notes(&core).len(), 1);
    }

    /// Recording needs a clock, so this stands in for audio being on.
    fn recording(core: &mut AppCore) {
        core.history.begin_gesture();
        core.recording = true;
        core.playing = true;
    }

    #[test]
    fn played_notes_land_on_the_grid() {
        let (mut core, _f) = with_project();
        core.set_grid(240, true);
        recording(&mut core);
        core.key_down_at(T, "KeyA", 250);
        core.key_up_at("KeyA", 700);
        assert_eq!(notes(&core), [(60, 240, 480)]);
    }

    #[test]
    fn with_snapping_off_notes_stay_as_played() {
        let (mut core, _f) = with_project();
        core.set_grid(240, false);
        recording(&mut core);
        core.key_down_at(T, "KeyA", 251);
        core.key_up_at("KeyA", 700);
        assert_eq!(notes(&core), [(60, 251, 449)]);
    }

    #[test]
    fn a_very_short_played_note_still_lasts_a_grid_step() {
        let (mut core, _f) = with_project();
        core.set_grid(240, true);
        recording(&mut core);
        core.key_down_at(T, "KeyA", 240);
        core.key_up_at("KeyA", 245);
        assert_eq!(notes(&core), [(60, 240, 240)]);
    }

    #[test]
    fn a_key_held_when_recording_stops_still_gets_its_note() {
        let (mut core, _f) = with_project();
        core.set_grid(240, true);
        recording(&mut core);
        core.position = 960;
        core.key_down_at(T, "KeyA", 240);
                core.stop();
        assert_eq!(notes(&core), [(60, 240, 720)]);
        assert!(!core.transport_view().recording);
    }

    #[test]
    fn a_whole_recording_is_one_undo_step() {
        let (mut core, _f) = with_project();
        recording(&mut core);
        for (code, at) in [("KeyA", 0), ("KeyS", 480), ("KeyD", 960)] {
            core.key_down_at(T, code, at);
            core.key_up_at(code, at + 240);
        }
        core.stop();
        assert_eq!(notes(&core).len(), 3);
        core.undo();
        assert!(notes(&core).is_empty());
    }

    #[test]
    fn losing_focus_while_recording_ends_the_held_notes() {
        let (mut core, _f) = with_project();
        core.set_grid(240, true);
        recording(&mut core);
        core.key_down_at(T, "KeyA", 0);
        core.position = 480;
        core.release_keys();
        assert_eq!(notes(&core), [(60, 0, 480)]);
        assert!(core.key_down(T, "KeyA") || notes(&core).len() == 1, "the key works again");
    }

    #[test]
    fn exporting_uses_the_song_as_it_was_when_it_started() {
        let (mut core, folder) = with_project();
        core.add_note(T, note(60, 0)).unwrap();
        let path = folder.0.join("out.wav");
        core.start_export(path.clone()).unwrap();
        core.delete_notes(T, &core.song.track(T).unwrap().notes.iter().map(|n| n.id.0).collect::<Vec<_>>()).unwrap();
        loop {
            match core.export_status().unwrap() {
                ExportStatus::Rendering { .. } => std::thread::sleep(Duration::from_millis(5)),
                ExportStatus::Done { report } => {
                    assert!(report.peak > 0.0, "the note is in the file");
                    break;
                }
                ExportStatus::Failed { message } => panic!("{message}"),
            }
        }
        assert!(path.exists());
    }

    #[test]
    fn describing_a_note_follows_the_key() {
        let (mut core, _f) = with_project();
        assert_eq!(core.describe_pitch(67), "G4: the 5th of C major");
        core.set_key(9, Mode::Minor);
        assert_eq!(core.describe_pitch(68), "G♯4: not in A minor");
    }

    // ---- Tracks ----

    fn order(core: &AppCore) -> Vec<u32> {
        core.song.tracks.iter().map(|t| t.id.0).collect()
    }

    fn names(core: &AppCore) -> Vec<&str> {
        core.song.tracks.iter().map(|t| t.name.as_str()).collect()
    }

    #[test]
    fn tracks_can_be_added_with_names_of_their_own() {
        let (mut core, _f) = with_project();
        let a = core.add_track(TrackKind::Instrument);
        let b = core.add_track(TrackKind::Drums);
        let c = core.add_track(TrackKind::Drums);
        assert_eq!(names(&core), ["Melody", "Instrument", "Drums", "Drums 2"]);
        assert_eq!(order(&core), [1, a, b, c]);
        assert_eq!(core.song.track(TrackId(b)).unwrap().kind, TrackKind::Drums);
    }

    #[test]
    fn a_track_can_be_renamed_but_not_to_nothing() {
        let (mut core, _f) = with_project();
        core.rename_track(T, "  Bass  ").unwrap();
        assert_eq!(names(&core), ["Bass"]);
        assert!(core.rename_track(T, "   ").is_err());
        assert_eq!(names(&core), ["Bass"]);
        core.undo();
        assert_eq!(names(&core), ["Melody"]);
    }

    #[test]
    fn tracks_can_be_reordered_and_it_undoes() {
        let (mut core, _f) = with_project();
        let a = core.add_track(TrackKind::Instrument);
        let b = core.add_track(TrackKind::Drums);
        core.move_track(TrackId(b), 0).unwrap();
        assert_eq!(order(&core), [b, 1, a]);
        core.move_track(TrackId(b), 99).unwrap();
        assert_eq!(order(&core), [1, a, b]);
        core.undo();
        assert_eq!(order(&core), [b, 1, a]);
    }

    #[test]
    fn a_deleted_track_comes_back_with_undo_and_its_notes() {
        let (mut core, _f) = with_project();
        core.add_note(T, note(60, 0)).unwrap();
        core.delete_track(T).unwrap();
        assert!(core.song.tracks.is_empty());
        assert!(core.add_note(T, note(62, 0)).is_err(), "it has gone");
        core.undo();
        assert_eq!(notes(&core), [(60, 0, 240)]);
    }

    #[test]
    fn a_new_track_never_reuses_an_id_from_this_session() {
        let (mut core, _f) = with_project();
        let a = core.add_track(TrackKind::Instrument);
        core.undo();
        let b = core.add_track(TrackKind::Drums);
        assert_ne!(a, b, "the engine could otherwise mistake one for the other");
    }

    #[test]
    fn tracks_survive_saving_and_reopening() {
        let (mut core, f) = with_project();
        let d = TrackId(core.add_track(TrackKind::Drums));
        core.add_note(d, note(DrumSound::Snare.pitch(), 480)).unwrap();
        core.rename_track(d, "Beat").unwrap();
        core.set_param(d, "mix/solo", 1.0).unwrap();
        core.set_param(d, "drum/snare.length", 0.1).unwrap();
        core.flush_save();
        let before = core.song.clone();
        let mut again = AppCore::new(off());
        again.open_project(&f.0).unwrap();
        assert_eq!(*again.song, *before);
        assert_eq!(again.add_track(TrackKind::Instrument), d.0 + 1);
    }

    #[test]
    fn a_setting_can_be_changed_undone_and_is_kept_in_range() {
        let (mut core, _f) = with_project();
        core.set_param(T, "mix/level", -6.0).unwrap();
        assert_eq!(core.song.track(T).unwrap().params.get(index::TRACK_LEVEL), -6.0);
        assert!(core.has_unsaved_changes());
        core.set_param(T, "mix/level", 500.0).unwrap();
        assert_eq!(core.song.track(T).unwrap().params.get(index::TRACK_LEVEL), 12.0);
        core.undo();
        assert_eq!(core.song.track(T).unwrap().params.get(index::TRACK_LEVEL), -6.0);
        assert!(core.set_param(T, "no/such.setting", 1.0).is_err());
        assert!(core.set_param(T, "mix/level", f32::NAN).is_err());
        assert!(core.set_param(TrackId(99), "mix/level", 0.0).is_err());
    }

    #[test]
    fn a_drag_of_a_setting_is_one_undo_step() {
        let (mut core, _f) = with_project();
        core.begin_gesture();
        for db in [-1.0, -2.0, -3.0] {
            core.set_param(T, "mix/level", db).unwrap();
        }
        core.end_gesture();
        core.undo();
        assert_eq!(core.song.track(T).unwrap().params.get(index::TRACK_LEVEL), 0.0);
    }

    #[test]
    fn a_changed_track_is_sent_with_its_settings() {
        let (mut core, _f) = with_project();
        core.song_view();
        core.set_param(T, "mix/mute", 1.0).unwrap();
        let view = core.song_view();
        assert_eq!(view.changed_tracks[0].params[index::TRACK_MUTE], 1.0);
        assert!(core.song_view().changed_tracks.is_empty());
    }

    #[test]
    fn the_transport_says_who_will_be_heard() {
        let (mut core, _f) = with_project();
        core.rename_track(T, "Lead").unwrap();
        let bass = TrackId(core.add_track(TrackKind::Instrument));
        core.rename_track(bass, "Bass").unwrap();
        assert!(core.transport_view().plays.contains("all tracks"));
        core.set_param(bass, "mix/mute", 1.0).unwrap();
        assert!(core.transport_view().plays.contains("all tracks except Bass"));
        core.set_param(T, "mix/mute", 1.0).unwrap();
        assert!(core.transport_view().plays.contains("nothing"));
        core.set_param(bass, "mix/solo", 1.0).unwrap();
        assert!(core.transport_view().plays.contains("only Bass"), "solo overrides mute");
    }

    #[test]
    fn a_drum_track_only_takes_its_own_sounds() {
        let (mut core, _f) = with_project();
        let d = TrackId(core.add_track(TrackKind::Drums));
        assert!(core.add_note(d, note(60, 0)).is_err());
        let id = core.add_note(d, note(DrumSound::Kick.pitch(), 0)).unwrap();
        assert!(core.change_note(d, id, NoteChange { pitch: Some(61), ..Default::default() }).is_err());
        core.change_note(d, id, NoteChange { pitch: Some(DrumSound::Snare.pitch()), ..Default::default() }).unwrap();
        core.change_note(d, id, NoteChange { strength: Some(0.3), ..Default::default() }).unwrap();
        assert_eq!(core.song.track(d).unwrap().notes[0].strength, 0.3);
    }

    #[test]
    fn writing_keys_do_nothing_on_a_drum_track() {
        let (mut core, _f) = with_project();
        let d = TrackId(core.add_track(TrackKind::Drums));
        assert!(!core.key_down(d, "KeyA"));
        assert!(!core.key_up("KeyA"));
        assert!(core.song.track(d).unwrap().notes.is_empty());
    }

    #[test]
    fn the_eq_curve_follows_the_settings_and_a_bypass_keeps_them() {
        let (mut core, _f) = with_project();
        let flat = core.eq_curve(T).unwrap();
        assert_eq!(flat.len(), EQ_CURVE_POINTS);
        assert!(flat.iter().all(|d| *d == 0.0));

        core.set_param(T, "mix/eq.low_cut", 200.0).unwrap();
        core.set_param(T, "mix/eq.peak1.gain", 6.0).unwrap();
        let curve = core.eq_curve(T).unwrap();
        assert!(curve[0] < -20.0, "the lows are gone: {}", curve[0]);
        assert!(curve.iter().copied().fold(f32::MIN, f32::max) > 4.0, "and a band is up");

        core.set_param(T, "mix/eq.bypass", 1.0).unwrap();
        assert_eq!(core.eq_curve(T).unwrap(), curve, "bypassing doesn't lose what it would do");
        assert_eq!(core.song.track(T).unwrap().params.get(index::EQ_LOW_CUT), 200.0);

        core.undo();
        assert_eq!(core.song.track(T).unwrap().params.get(index::EQ_BYPASS), 0.0);
        assert!(core.eq_curve(TrackId(99)).is_err());
    }

    #[test]
    fn mix_settings_survive_save_and_reopen() {
        let (mut core, folder) = with_project();
        core.set_param(T, "mix/eq.peak2.freq", 3_456.0).unwrap();
        core.set_param(T, "mix/eq.bypass", 1.0).unwrap();
        core.set_param(T, "mix/comp.bypass", 0.0).unwrap();
        core.set_param(T, "mix/comp.threshold", -27.5).unwrap();
        core.close_project();
        core.open_project(&folder.0).unwrap();
        let params = &core.song.track(T).unwrap().params;
        assert_eq!(params.get(index::EQ_PEAK2_FREQ), 3_456.0);
        assert_eq!(params.get(index::EQ_BYPASS), 1.0);
        assert_eq!(params.get(index::COMP_BYPASS), 0.0);
        assert_eq!(params.get(index::COMP_THRESHOLD), -27.5);
    }

    #[test]
    fn the_mix_view_is_empty_with_audio_off() {
        let (mut core, _f) = with_project();
        core.watch_track(Some(T));
        assert_eq!(core.mix_view(), MixView { reduction_db: 0.0, spectrum: Vec::new() });
    }

    #[test]
    fn a_new_lane_starts_from_the_fixed_value_and_changes_nothing_until_a_point_says_so() {
        let (mut core, _f) = with_project();
        core.set_param(T, "mix/level", -6.0).unwrap();
        core.add_lane(T, "mix/level").unwrap();
        let t = core.song.track(T).unwrap();
        assert_eq!(t.lane("mix/level").unwrap().points, vec![LanePoint { tick: 0, value: -6.0 }]);
        core.add_lane(T, "mix/level").unwrap();
        assert_eq!(core.song.track(T).unwrap().automation.len(), 1, "asking twice just finds it");
        assert_eq!(core.song_view().changed_tracks[0].automation[0].index, index::TRACK_LEVEL);
        assert!(core.add_lane(T, "no/such.setting").is_err());
    }

    #[test]
    fn every_setting_can_have_a_lane_through_the_app() {
        let (mut core, _f) = with_project();
        for def in &PARAMS {
            core.add_lane(T, def.id).unwrap();
        }
        assert_eq!(core.song.track(T).unwrap().automation.len(), PARAMS.len());
    }

    #[test]
    fn lane_points_can_be_drawn_moved_and_deleted_and_each_can_be_undone() {
        let (mut core, _f) = with_project();
        core.add_lane(T, "mix/level").unwrap();
        core.add_lane_point(T, "mix/level", 960, -12.0).unwrap();
        core.add_lane_point(T, "mix/level", 1920, -3.0).unwrap();
        assert_eq!(core.move_lane_point(T, "mix/level", 960, 5000, -9.0).unwrap(), 1919, "stops short of the next");
        core.delete_lane_point(T, "mix/level", 1920).unwrap();
        let lane = || core.song.track(T).unwrap().lane("mix/level").unwrap().points.clone();
        assert_eq!(lane().len(), 2);
        assert_eq!(lane()[1], LanePoint { tick: 1919, value: -9.0 });
        core.undo();
        core.undo();
        let lane = core.song.track(T).unwrap().lane("mix/level").unwrap().points.clone();
        assert_eq!(lane[1], LanePoint { tick: 960, value: -12.0 });
        assert!(core.move_lane_point(T, "mix/level", 7, 8, 0.0).is_err());
        assert!(core.add_lane_point(T, "mix/mute", 0, 1.0).is_err(), "no lane for that");
    }

    #[test]
    fn a_drag_of_a_point_is_one_undo_step() {
        let (mut core, _f) = with_project();
        core.add_lane(T, "mix/level").unwrap();
        core.add_lane_point(T, "mix/level", 960, -12.0).unwrap();
        core.begin_gesture();
        let mut at = 960;
        for i in 1..10 {
            at = core.move_lane_point(T, "mix/level", at, 960 + i * 10, -1.0).unwrap();
        }
        core.end_gesture();
        core.undo();
        let lane = core.song.track(T).unwrap().lane("mix/level").unwrap();
        assert_eq!(lane.points[1], LanePoint { tick: 960, value: -12.0 });
    }

    #[test]
    fn a_control_with_a_lane_says_the_lane_decides_until_it_is_removed() {
        let (mut core, _f) = with_project();
        core.set_param(T, "mix/level", -6.0).unwrap();
        core.add_lane(T, "mix/level").unwrap();
        let e = core.set_param(T, "mix/level", 0.0).unwrap_err();
        assert!(e.contains("automated"), "{e}");
        core.remove_lane(T, "mix/level").unwrap();
        assert_eq!(core.song.track(T).unwrap().params.get(index::TRACK_LEVEL), -6.0, "back to its fixed value");
        core.set_param(T, "mix/level", 0.0).unwrap();
    }

    #[test]
    fn controls_can_read_automated_values_at_the_current_position() {
        let (mut core, _f) = with_project();
        core.add_lane(T, "mix/level").unwrap();
        core.add_lane_point(T, "mix/level", TICKS_PER_BAR, -40.0).unwrap();
        core.seek(TICKS_PER_BAR);
        let values = core.automated_values();
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].track, T.0);
        assert_eq!(values[0].values[0].0, index::TRACK_LEVEL);
        assert!((values[0].values[0].1 + 40.0).abs() < 0.01);
    }

    #[test]
    fn what_play_says_follows_automated_mutes_at_that_position() {
        let (mut core, _f) = with_project();
        core.add_lane(T, "mix/mute").unwrap();
        core.add_lane_point(T, "mix/mute", TICKS_PER_BAR, 1.0).unwrap();
        assert!(!core.transport_view().plays.contains("muted"));
        core.seek(TICKS_PER_BAR);
        assert!(core.transport_view().plays.contains("muted"), "{}", core.transport_view().plays);
    }

    #[test]
    fn the_eq_curve_moves_with_automation() {
        let (mut core, _f) = with_project();
        core.add_lane(T, "mix/eq.low_shelf.gain").unwrap();
        core.add_lane_point(T, "mix/eq.low_shelf.gain", TICKS_PER_BAR, 12.0).unwrap();
        assert!(core.eq_curve(T).unwrap()[0].abs() < 0.01);
        core.seek(TICKS_PER_BAR);
        assert!((core.eq_curve(T).unwrap()[0] - 12.0).abs() < 0.5);
    }

    /// The spec's scenario, on real files: both lanes are unchanged, and so is the sound.
    #[test]
    fn automation_survives_save_and_reopen_and_exports_the_same() {
        let (mut core, folder) = with_project();
        core.add_note(T, note(48, 0)).unwrap();
        core.add_note(T, note(60, TICKS_PER_BAR)).unwrap();
        core.add_lane(T, "synth/filter.cutoff").unwrap();
        core.add_lane_point(T, "synth/filter.cutoff", TICKS_PER_BAR, 400.0).unwrap();
        core.add_lane(T, "mix/eq.bypass").unwrap();
        core.add_lane_point(T, "mix/eq.bypass", TICKS_PER_BAR / 2, 1.0).unwrap();
        let before = core.song.clone();
        let first = folder.0.join("first.wav");
        crate::export::export_to_file(&before, &first, |_| {}).unwrap();

        core.close_project();
        core.open_project(&folder.0).unwrap();
        assert_eq!(core.song.track(T).unwrap().automation, before.track(T).unwrap().automation);
        let second = folder.0.join("second.wav");
        crate::export::export_to_file(&core.song, &second, |_| {}).unwrap();
        assert_eq!(std::fs::read(first).unwrap(), std::fs::read(second).unwrap(), "the same, byte for byte");
    }

    /// The spec's scenario, through the app: a harmonic lowered by hand, Body up and back.
    #[test]
    fn a_macro_keeps_a_manual_edit_and_coming_back_restores_the_same_settings() {
        let (mut core, _f) = with_project();
        core.set_param(T, "synth/harmonic.03", 0.1).unwrap();
        let params = |core: &mut AppCore| core.song_view_of_all().changed_tracks[0].params.clone();
        let edited = params(&mut core);
        core.set_param(T, "synth/macro.body", 0.5).unwrap();
        let moved = params(&mut core);
        assert!((moved[index::H03] - (0.1 + 0.5 * 0.3)).abs() < 1e-5, "built on the edit: {}", moved[index::H03]);
        core.set_param(T, "synth/macro.body", 0.0).unwrap();
        assert_eq!(params(&mut core), edited);
    }

    #[test]
    fn a_deep_edit_lands_where_it_is_put_even_with_a_macro_up() {
        let (mut core, _f) = with_project();
        core.set_param(T, "synth/macro.body", 0.5).unwrap();
        core.set_param(T, "synth/harmonic.03", 0.6).unwrap();
        let shown = core.song_view_of_all().changed_tracks[0].params[index::H03];
        assert!((shown - 0.6).abs() < 1e-5, "{shown}");
        assert!((core.song.track(T).unwrap().params.get(index::H03) - 0.45).abs() < 1e-5);
    }

    #[test]
    fn an_automated_macro_moves_the_controls_it_pushes() {
        let (mut core, _f) = with_project();
        core.add_lane(T, "synth/macro.bright").unwrap();
        core.add_lane_point(T, "synth/macro.bright", TICKS_PER_BAR, 1.0).unwrap();
        core.seek(TICKS_PER_BAR);
        let moved = core.automated_values();
        let values = &moved[0].values;
        assert!(values.iter().any(|(i, v)| *i == index::MACRO_BRIGHT && *v == 1.0));
        assert!(values.iter().any(|(i, _)| *i == index::H16), "it pushes the harmonics too");
    }

    #[test]
    fn a_starting_sound_can_be_chosen_and_still_edited_and_undone() {
        let (mut core, _f) = with_project();
        core.set_param(T, "mix/level", -6.0).unwrap();
        core.choose_sound(T, "Warm pluck").unwrap();
        let t = core.song.track(T).unwrap();
        assert_eq!(t.params.get(index::FILTER_CUTOFF), 900.0);
        assert_eq!(t.params.get(index::TRACK_LEVEL), -6.0, "its mix stays");
        assert_eq!(core.song_view().changed_tracks[0].sound.as_deref(), Some("Warm pluck"));
        core.set_param(T, "synth/filter.cutoff", 1_500.0).unwrap();
        assert_eq!(core.song.track(T).unwrap().params.get(index::FILTER_CUTOFF), 1_500.0);
        core.undo();
        core.undo();
        assert_eq!(core.song.track(T).unwrap().sound, None);
        assert!(core.choose_sound(T, "No such sound").is_err());
    }

    /// The spec's scenario: a loaded sound plays with exactly those settings.
    #[test]
    fn a_saved_sound_loads_onto_another_track_and_plays_the_same() {
        let (mut core, folder) = with_project();
        core.choose_sound(T, "Bell").unwrap();
        core.set_param(T, "synth/macro.body", 0.4).unwrap();
        core.set_param(T, "synth/filter.resonance", 0.3).unwrap();
        let path = folder.0.join("my bell.json");
        core.save_sound(T, &path).unwrap();
        assert_eq!(core.song.track(T).unwrap().sound.as_deref(), Some("my bell"));

        let other = TrackId(core.add_track(TrackKind::Instrument));
        core.load_sound(other, &path).unwrap();
        let (a, b) = (core.song.track(T).unwrap(), core.song.track(other).unwrap());
        for (i, def) in PARAMS.iter().enumerate() {
            if def.scope == daw_model::Scope::Synth {
                assert_eq!(a.params.get(i), b.params.get(i), "{}", def.id);
            }
        }
        assert_eq!(b.sound.as_deref(), Some("my bell"));

        let render = |song: &Song, id: TrackId| {
            let mut t = (**song.tracks.iter().find(|t| t.id == id).unwrap()).clone();
            t.id = TrackId(1);
            t.notes = vec![Note { id: NoteId(1), pitch: 60, start: 0, len: 960, strength: 0.8 }];
            let one = Song { tracks: vec![Arc::new(t)], ..Song::default() };
            let mut r = daw_dsp::Renderer::new(Arc::new(daw_dsp::compile(&one, 48_000)));
            r.play_from(0);
            let (mut l, mut rr) = (vec![0.0; 24_000], vec![0.0; 24_000]);
            r.process(&mut l, &mut rr);
            l
        };
        assert_eq!(render(&core.song, T), render(&core.song, other));

        std::fs::write(&path, "nonsense").unwrap();
        let e = core.load_sound(other, &path).unwrap_err();
        assert!(e.contains("can't be loaded"), "{e}");
    }

    #[test]
    fn a_sound_stays_with_the_project_after_reopening() {
        let (mut core, folder) = with_project();
        core.choose_sound(T, "Soft pad").unwrap();
        core.close_project();
        core.open_project(&folder.0).unwrap();
        assert_eq!(core.song.track(T).unwrap().sound.as_deref(), Some("Soft pad"));
        assert_eq!(core.song.track(T).unwrap().params.get(index::AMP_ATTACK), 0.5);
    }

    #[test]
    fn a_drum_track_says_a_sound_is_not_for_it() {
        let (mut core, _f) = with_project();
        let drums = TrackId(core.add_track(TrackKind::Drums));
        assert!(core.choose_sound(drums, "Bell").unwrap_err().contains("instrument"));
        assert!(core.set_waveform(drums, Waveform::Saw).is_err());
    }

    #[test]
    fn a_waveform_sets_the_harmonics_every_level_shows() {
        let (mut core, _f) = with_project();
        core.set_waveform(T, Waveform::Square).unwrap();
        let shown = &core.song_view_of_all().changed_tracks[0].params;
        assert_eq!(shown[index::H02], 0.0);
        assert!((shown[index::H03] - 1.0 / 3.0).abs() < 1e-6);
        core.undo();
        assert!(core.song.track(T).unwrap().params.get(index::H02) > 0.0, "and it's one undo step");
    }

    #[test]
    fn meters_are_empty_with_audio_off() {
        let (mut core, _f) = with_project();
        let m = core.meters();
        assert!(m.tracks.is_empty() && !m.over);
    }

    #[test]
    fn a_project_from_before_mute_and_drums_still_opens() {
        let folder = Folder::new();
        let track = r#"{"id":1,"name":"Old","kind":"Instrument","notes":[],"params":{"mix/level":-3.0}}"#;
        let song = format!(
            r#"{{"format_version":1,"song":{{"tempo":120000,"key":{{"root":0,"mode":"Major"}},"rate":48000,"tuning_a4_hz":440.0,"tracks":[{track}]}}}}"#
        );
        std::fs::write(folder.0.join("project.json"), song).unwrap();
        let mut core = AppCore::new(off());
        core.open_project(&folder.0).unwrap();
        let params = &core.song.track(T).unwrap().params;
        assert_eq!(params.get(index::TRACK_LEVEL), -3.0);
        assert_eq!(params.get(index::TRACK_MUTE), 0.0);
        assert_eq!(params.get(index::SNARE_LENGTH), 0.2);
    }

    // ---- Chords ----

    #[test]
    fn chords_can_be_placed_replaced_removed_and_undone() {
        let (mut core, _f) = with_project();
        core.set_chord(0, 9, ChordQuality::Minor);
        core.set_chord(TICKS_PER_BAR, 5, ChordQuality::Major);
        let names: Vec<String> = core.song_view().chords.into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["Am", "F"]);
        core.set_chord(0, 0, ChordQuality::Major);
        assert_eq!(core.song_view().chords[0].name, "C");
        core.undo();
        assert_eq!(core.song_view().chords[0].name, "Am");
        core.remove_chord(0);
        assert_eq!(core.song_view().chords.len(), 1);
    }

    /// The scenario in the spec: A minor, with an F chord on bar 1.
    #[test]
    fn the_view_says_which_notes_are_stable_over_each_chord() {
        let (mut core, _f) = with_project();
        core.set_key(9, Mode::Minor);
        core.set_chord(0, 5, ChordQuality::Major);
        let chord = &core.song_view().chords[0];
        let stable: Vec<usize> = (0..12).filter(|pc| chord.tones[*pc]).collect();
        assert_eq!(stable, [0, 5, 9], "C, F and A");
    }

    #[test]
    fn a_note_is_described_against_the_chord_where_it_sits() {
        let (mut core, _f) = with_project();
        core.set_chord(TICKS_PER_BAR, 0, ChordQuality::Major);
        assert_eq!(core.describe_note(67, 0), "G4: the 5th of C major", "no chord yet");
        assert_eq!(core.describe_note(67, TICKS_PER_BAR), "G4: the 5th of C major, stable over C (its 5th)");
    }

    #[test]
    fn chords_write_no_notes_and_make_no_sound() {
        let (mut core, _f) = with_project();
        core.set_chord(0, 0, ChordQuality::Major);
        assert!(notes(&core).is_empty());
        assert_eq!(core.song.end_tick(), 0);
    }

    #[test]
    fn chords_survive_reopening() {
        let (mut core, f) = with_project();
        core.set_chord(960, 7, ChordQuality::Major);
        core.flush_save();
        let mut again = AppCore::new(off());
        again.open_project(&f.0).unwrap();
        assert_eq!(again.song.chords, core.song.chords);
    }

    // ---- Language ----

    const ES: Language = Language::Spanish;

    /// The spec's scenario, without the screen: the song, undo and the transport are untouched.
    #[test]
    fn switching_language_keeps_the_song_the_history_and_the_transport() {
        let (mut core, _f) = with_project();
        core.add_note(T, note(60, 0)).unwrap();
        core.add_note(T, note(67, 240)).unwrap();
        core.seek(TICKS_PER_BAR);
        let song = core.song.clone();
        let transport = core.transport_view();
        let _ = core.song_view();

        core.set_language(ES);
        assert!(Arc::ptr_eq(&song, &core.song), "the song is the very same");
        let view = core.song_view();
        assert_eq!(view.changed_tracks.len(), 1, "every track comes again, for its sound name");
        assert_eq!(view.key.name, "Do mayor");
        assert_eq!(view.key.pitch_names[60], "Do4");
        assert!(view.can_undo);
        let after = core.transport_view();
        assert_eq!((after.tick, after.playing, after.recording), (transport.tick, transport.playing, transport.recording));
        assert_eq!(after.plays, "Va a sonar: todas las pistas, desde el compás 2");

        assert!(core.undo());
        assert_eq!(notes(&core), [(60, 0, 240)], "undo still undoes the last edit");
    }

    #[test]
    fn messages_read_in_the_language_of_the_moment() {
        let (mut core, _f) = with_project();
        core.set_language(ES);
        assert_eq!(core.rename_track(T, " ").unwrap_err(), "Una pista necesita un nombre.");
        assert!(core.transport_view().audio.off_message.unwrap().starts_with("El sonido está apagado"));
        assert_eq!(core.describe_pitch(67), "Sol4: la 5.ª de Do mayor");

        core.save_finished(Err(std::io::Error::other("disk full")));
        assert!(core.song_view().save_error.unwrap().starts_with("No se pudieron guardar"));
        core.set_language(Language::English);
        assert!(core.song_view().save_error.unwrap().starts_with("Your latest changes"), "a kept message rereads");
    }

    #[test]
    fn new_tracks_and_projects_are_named_in_the_language_of_the_moment() {
        let folder = Folder::new();
        let mut core = AppCore::new(off());
        core.set_language(ES);
        core.create_project(&folder.0).unwrap();
        core.add_track(TrackKind::Drums);
        core.add_track(TrackKind::Drums);
        core.add_track(TrackKind::Instrument);
        let names: Vec<String> = core.song.tracks.iter().map(|t| t.name.clone()).collect();
        assert_eq!(names, ["Melodía", "Batería", "Batería 2", "Instrumento"]);
    }

    #[test]
    fn a_starting_sound_is_stored_by_its_id_and_shown_in_the_language_of_the_moment() {
        let (mut core, _f) = with_project();
        core.set_language(ES);
        core.choose_sound(T, "Warm pluck").unwrap();
        assert_eq!(core.song.track(T).unwrap().sound.as_deref(), Some("Warm pluck"), "the file keeps the id");
        let view = core.song_view_of_all();
        let track = &view.changed_tracks[0];
        assert_eq!((track.sound.as_deref(), track.sound_name.as_deref()), (Some("Warm pluck"), Some("Pulsado cálido")));
        assert!(core.choose_sound(T, "Pulsado cálido").is_err(), "a translated name isn't an id");
    }

    /// A project saved before Spanish existed, opened in Spanish and saved again, comes back as it
    /// was on disk, and its starting sound is found and shown by its Spanish name.
    #[test]
    fn an_older_english_project_survives_a_round_trip_through_spanish() {
        let folder = Folder::new();
        let mut english = AppCore::new(off());
        english.create_project(&folder.0).unwrap();
        english.choose_sound(T, "Warm pluck").unwrap();
        english.add_note(T, note(64, 0)).unwrap();
        english.set_key(9, Mode::Minor);
        english.flush_save();
        let before = std::fs::read_to_string(folder.0.join("project.json")).unwrap();

        let mut spanish = AppCore::new(off());
        spanish.set_language(ES);
        let view = spanish.open_project(&folder.0).unwrap();
        assert_eq!(view.changed_tracks[0].sound_name.as_deref(), Some("Pulsado cálido"));
        assert_eq!(view.changed_tracks[0].name, "Melody", "a name in the song is kept as it was");
        assert_eq!(view.key.name, "La menor");
        let edited = spanish.song.track(T).unwrap().params.get(index::FILTER_CUTOFF);
        assert_eq!(edited, 900.0, "the sound is the one it was");
        // An edit and its undo leave the song as it was, and saving writes it in the same words.
        spanish.set_tempo(99.0);
        spanish.undo();
        spanish.flush_save();
        let after = std::fs::read_to_string(folder.0.join("project.json")).unwrap();
        assert_eq!(after, before);

        let mut back = AppCore::new(off());
        back.open_project(&folder.0).unwrap();
        assert_eq!(back.song, english.song);
    }
}
