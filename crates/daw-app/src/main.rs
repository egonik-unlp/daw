//! The Tauri layer: each command locks `AppCore`, calls it, and returns what the interface reads
//! back. Nothing here decides anything about the song.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use daw_app::core::{NewNote, NoteChange};
use daw_app::entry::EntryMode;
use daw_app::export::ExportStatus;
use daw_app::view::{
    AutomatedView, DrumSoundView, EntryView, MeterView, MixView, ParamDefView, SongView, StartingSoundView, TransportView,
};
use daw_app::settings::{self, Settings};
use daw_app::{Audio, AppCore, recent};
use daw_engine::{Engine, prepare_process};
use daw_model::text::Name;
use daw_model::{ChordQuality, DrumSound, Language, Mode, PARAMS, STARTING_SOUNDS, Song, TrackId, TrackKind, Waveform, file};
use serde::{Deserialize, Serialize};
use tauri::{Manager, RunEvent, State};
use tauri_plugin_dialog::DialogExt;

type Core<'a> = State<'a, Arc<Mutex<AppCore>>>;
type Languages<'a> = State<'a, LanguageChoice>;

/// The system's language, read once at start, and what the user chose over it.
struct LanguageChoice {
    system: Language,
    settings: Mutex<Settings>,
}

const HOUSEKEEPING_EVERY: Duration = Duration::from_millis(100);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppState {
    project: Option<String>,
    song: SongView,
    transport: TransportView,
    entry: EntryView,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LanguageView {
    /// What the interface speaks now.
    language: Language,
    /// What the user chose. `None` follows the system.
    choice: Option<Language>,
    system: Language,
}

/// Everything that carries text, for after the language changes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TextViews {
    language: LanguageView,
    param_defs: Vec<ParamDefView>,
    starting_sounds: Vec<StartingSoundView>,
    drum_sounds: Vec<DrumSoundView>,
    state: AppState,
}

fn language_view(core: &AppCore, languages: &LanguageChoice) -> LanguageView {
    LanguageView { language: core.language(), choice: languages.settings.lock().unwrap().language, system: languages.system }
}

fn app_state(core: &mut AppCore) -> AppState {
    AppState {
        project: core.project_name(),
        song: core.song_view(),
        transport: core.transport_view(),
        entry: core.entry_view(),
    }
}

// ---- Projects ----

#[tauri::command]
fn recent_projects() -> Vec<String> {
    recent::load()
}

#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    let folder = app.dialog().file().blocking_pick_folder()?;
    Some(folder.into_path().ok()?.display().to_string())
}

/// The self-test's temporary folders don't belong in the user's list.
fn remember(folder: &std::path::Path) {
    if !cfg!(feature = "selftest") {
        recent::remember(folder);
    }
}

#[tauri::command]
fn create_project(core: Core, folder: String) -> Result<AppState, String> {
    let mut core = core.lock().unwrap();
    let folder = PathBuf::from(folder);
    core.create_project(&folder)?;
    remember(&folder);
    core.forget_shown();
    Ok(app_state(&mut core))
}

#[tauri::command]
fn open_project(core: Core, folder: String) -> Result<AppState, String> {
    let mut core = core.lock().unwrap();
    let folder = PathBuf::from(folder);
    core.open_project(&folder)?;
    remember(&folder);
    core.forget_shown();
    Ok(app_state(&mut core))
}

#[tauri::command]
fn close_project(core: Core) {
    core.lock().unwrap().close_project();
}

/// Everything, for when the page has just loaded.
#[tauri::command]
fn current_state(core: Core) -> AppState {
    let mut core = core.lock().unwrap();
    core.forget_shown();
    app_state(&mut core)
}

#[tauri::command]
fn song_view(core: Core) -> SongView {
    core.lock().unwrap().song_view()
}

// ---- Edits ----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NoteFields {
    pitch: u8,
    start: u64,
    len: u64,
    strength: Option<f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NoteChangeFields {
    pitch: Option<u8>,
    start: Option<u64>,
    len: Option<u64>,
    strength: Option<f32>,
}

#[tauri::command]
fn add_note(core: Core, track: u32, note: NoteFields) -> Result<(u64, SongView), String> {
    let mut core = core.lock().unwrap();
    let new = NewNote { pitch: note.pitch, start: note.start, len: note.len, strength: note.strength };
    let id = core.add_note(TrackId(track), new)?;
    Ok((id, core.song_view()))
}

#[tauri::command]
fn change_note(core: Core, track: u32, note: u64, change: NoteChangeFields) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    let change = NoteChange {
        pitch: change.pitch,
        start: change.start,
        len: change.len,
        strength: change.strength,
    };
    core.change_note(TrackId(track), note, change)?;
    Ok(core.song_view())
}

#[tauri::command]
fn delete_notes(core: Core, track: u32, notes: Vec<u64>) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.delete_notes(TrackId(track), &notes)?;
    Ok(core.song_view())
}

#[tauri::command]
fn set_tempo(core: Core, bpm: f64) -> SongView {
    let mut core = core.lock().unwrap();
    core.set_tempo(bpm);
    core.song_view()
}

#[tauri::command]
fn set_key(core: Core, root: u8, minor: bool) -> SongView {
    let mut core = core.lock().unwrap();
    core.set_key(root, if minor { Mode::Minor } else { Mode::Major });
    core.song_view()
}

#[tauri::command]
fn set_chord(core: Core, start: u64, root: u8, quality: ChordQuality) -> SongView {
    let mut core = core.lock().unwrap();
    core.set_chord(start, root, quality);
    core.song_view()
}

#[tauri::command]
fn remove_chord(core: Core, start: u64) -> SongView {
    let mut core = core.lock().unwrap();
    core.remove_chord(start);
    core.song_view()
}

#[tauri::command]
fn add_track(core: Core, kind: TrackKind) -> (u32, SongView) {
    let mut core = core.lock().unwrap();
    let id = core.add_track(kind);
    (id, core.song_view())
}

#[tauri::command]
fn rename_track(core: Core, track: u32, name: String) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.rename_track(TrackId(track), &name)?;
    Ok(core.song_view())
}

#[tauri::command]
fn move_track(core: Core, track: u32, to: usize) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.move_track(TrackId(track), to)?;
    Ok(core.song_view())
}

#[tauri::command]
fn delete_track(core: Core, track: u32) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.delete_track(TrackId(track))?;
    Ok(core.song_view())
}

#[tauri::command]
fn set_param(core: Core, track: u32, id: String, value: f32) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.set_param(TrackId(track), &id, value)?;
    Ok(core.song_view())
}

#[tauri::command]
fn add_lane(core: Core, track: u32, setting: String) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.add_lane(TrackId(track), &setting)?;
    Ok(core.song_view())
}

#[tauri::command]
fn remove_lane(core: Core, track: u32, setting: String) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.remove_lane(TrackId(track), &setting)?;
    Ok(core.song_view())
}

#[tauri::command]
fn add_lane_point(core: Core, track: u32, setting: String, tick: u64, value: f32) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.add_lane_point(TrackId(track), &setting, tick, value)?;
    Ok(core.song_view())
}

#[tauri::command]
fn move_lane_point(core: Core, track: u32, setting: String, from: u64, to: u64, value: f32) -> Result<(u64, SongView), String> {
    let mut core = core.lock().unwrap();
    let landed = core.move_lane_point(TrackId(track), &setting, from, to, value)?;
    Ok((landed, core.song_view()))
}

#[tauri::command]
fn delete_lane_point(core: Core, track: u32, setting: String, tick: u64) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.delete_lane_point(TrackId(track), &setting, tick)?;
    Ok(core.song_view())
}

fn starting_sound_views(language: Language) -> Vec<StartingSoundView> {
    STARTING_SOUNDS.iter().map(|s| StartingSoundView::new(s, language)).collect()
}

#[tauri::command]
fn starting_sounds(core: Core) -> Vec<StartingSoundView> {
    starting_sound_views(core.lock().unwrap().language())
}

/// `id` is the starting sound's id, which the track stores whatever the language.
#[tauri::command]
fn choose_sound(core: Core, track: u32, id: String) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.choose_sound(TrackId(track), &id)?;
    Ok(core.song_view())
}

#[tauri::command]
fn set_waveform(core: Core, track: u32, shape: Waveform) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.set_waveform(TrackId(track), shape)?;
    Ok(core.song_view())
}

/// The language of the moment, for commands that can't hold the lock while a dialog is open.
fn language_of(app: &tauri::AppHandle) -> Language {
    app.state::<Arc<Mutex<AppCore>>>().lock().unwrap().language()
}

#[tauri::command]
async fn pick_sound_file(app: tauri::AppHandle, saving: bool) -> Option<String> {
    let language = language_of(&app);
    let dialog = app.dialog().file().add_filter(Name::SoundFiles.render(language), &["json"]);
    let chosen = if saving {
        dialog.set_file_name(Name::SoundFileName.render(language)).blocking_save_file()
    } else {
        dialog.blocking_pick_file()
    };
    let path = chosen?.into_path().ok()?;
    let with_extension = if path.extension().is_some() { path } else { path.with_extension("json") };
    Some(with_extension.display().to_string())
}

#[tauri::command]
fn save_sound(core: Core, track: u32, path: String) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.save_sound(TrackId(track), &PathBuf::from(path))?;
    Ok(core.song_view())
}

#[tauri::command]
fn load_sound(core: Core, track: u32, path: String) -> Result<SongView, String> {
    let mut core = core.lock().unwrap();
    core.load_sound(TrackId(track), &PathBuf::from(path))?;
    Ok(core.song_view())
}

fn param_def_views(language: Language) -> Vec<ParamDefView> {
    PARAMS.iter().map(|p| ParamDefView::new(p, language)).collect()
}

fn drum_sound_views(language: Language) -> Vec<DrumSoundView> {
    DrumSound::ALL.into_iter().map(|s| DrumSoundView::new(s, language)).collect()
}

/// Every setting there is, as the controls show them. Only their wording changes while the app
/// runs, with the language.
#[tauri::command]
fn param_defs(core: Core) -> Vec<ParamDefView> {
    param_def_views(core.lock().unwrap().language())
}

#[tauri::command]
fn drum_sounds(core: Core) -> Vec<DrumSoundView> {
    drum_sound_views(core.lock().unwrap().language())
}

// ---- Language ----

#[tauri::command]
fn language(core: Core, languages: Languages) -> LanguageView {
    language_view(&core.lock().unwrap(), &languages)
}

/// Remembers the choice, `None` meaning to follow the system, and hands back everything that
/// carries text. The song, undo, the selection and playback are left as they are.
#[tauri::command]
fn set_language(core: Core, languages: Languages, choice: Option<Language>) -> TextViews {
    let chosen = {
        let mut kept = languages.settings.lock().unwrap();
        kept.language = choice;
        if !cfg!(feature = "selftest") {
            settings::save(&kept);
        }
        kept.language(languages.system)
    };
    let mut core = core.lock().unwrap();
    core.set_language(chosen);
    TextViews {
        language: language_view(&core, &languages),
        param_defs: param_def_views(chosen),
        starting_sounds: starting_sound_views(chosen),
        drum_sounds: drum_sound_views(chosen),
        state: app_state(&mut core),
    }
}

#[tauri::command]
fn begin_gesture(core: Core) {
    core.lock().unwrap().begin_gesture();
}

#[tauri::command]
fn end_gesture(core: Core) {
    core.lock().unwrap().end_gesture();
}

#[tauri::command]
fn undo(core: Core) -> SongView {
    let mut core = core.lock().unwrap();
    core.undo();
    core.song_view()
}

#[tauri::command]
fn redo(core: Core) -> SongView {
    let mut core = core.lock().unwrap();
    core.redo();
    core.song_view()
}

#[tauri::command]
fn describe_pitch(core: Core, pitch: u8, tick: Option<u64>) -> String {
    let core = core.lock().unwrap();
    match tick {
        Some(tick) => core.describe_note(pitch, tick),
        None => core.describe_pitch(pitch),
    }
}

// ---- Transport ----

#[tauri::command]
fn transport(core: Core) -> TransportView {
    core.lock().unwrap().transport_view()
}

/// What a playing interface needs on every frame.
#[tauri::command]
fn poll(core: Core) -> (TransportView, MeterView, Vec<AutomatedView>) {
    let mut core = core.lock().unwrap();
    let meters = core.meters();
    (core.transport_view(), meters, core.automated_values())
}

#[tauri::command]
fn watch_track(core: Core, track: Option<u32>) {
    core.lock().unwrap().watch_track(track.map(TrackId));
}

#[tauri::command]
fn mix_view(core: Core) -> MixView {
    core.lock().unwrap().mix_view()
}

#[tauri::command]
fn eq_curve(core: Core, track: u32) -> Result<Vec<f32>, String> {
    core.lock().unwrap().eq_curve(TrackId(track))
}

#[tauri::command]
fn play(core: Core) -> TransportView {
    let mut core = core.lock().unwrap();
    core.play();
    core.transport_view()
}

/// Returns the song too, because stopping a recording can write notes.
#[tauri::command]
fn stop(core: Core) -> (TransportView, SongView) {
    let mut core = core.lock().unwrap();
    core.stop();
    (core.transport_view(), core.song_view())
}

#[tauri::command]
fn record(core: Core) -> TransportView {
    let mut core = core.lock().unwrap();
    core.start_recording();
    core.transport_view()
}

#[tauri::command]
fn seek(core: Core, tick: u64) -> TransportView {
    let mut core = core.lock().unwrap();
    core.seek(tick);
    core.transport_view()
}

#[tauri::command]
fn set_metronome(core: Core, on: bool) -> TransportView {
    let mut core = core.lock().unwrap();
    core.set_metronome(on);
    core.transport_view()
}

// ---- Hearing and writing notes ----

#[tauri::command]
fn preview_on(core: Core, key: u32, track: u32, pitch: u8) {
    core.lock().unwrap().preview_on(key, TrackId(track), pitch);
}

#[tauri::command]
fn preview_off(core: Core, key: u32) {
    core.lock().unwrap().preview_off(key);
}

#[tauri::command]
fn set_previews(core: Core, on: bool) -> EntryView {
    let mut core = core.lock().unwrap();
    core.set_previews(on);
    core.entry_view()
}

#[tauri::command]
fn set_entry_mode(core: Core, chromatic: bool) -> EntryView {
    let mut core = core.lock().unwrap();
    core.set_entry_mode(if chromatic { EntryMode::Chromatic } else { EntryMode::KeyLocked });
    core.entry_view()
}

#[tauri::command]
fn set_grid(core: Core, ticks: u64, snap: bool) -> EntryView {
    let mut core = core.lock().unwrap();
    core.set_grid(ticks, snap);
    core.entry_view()
}

#[tauri::command]
fn set_cursor(core: Core, tick: u64) -> EntryView {
    let mut core = core.lock().unwrap();
    core.set_cursor(tick);
    core.entry_view()
}

#[tauri::command]
fn move_cursor(core: Core, steps: i64) -> EntryView {
    let mut core = core.lock().unwrap();
    core.move_cursor(steps);
    core.entry_view()
}

/// `None` when nothing changed that the interface needs to read back.
#[tauri::command]
fn key_down(core: Core, track: u32, code: String) -> Option<(SongView, EntryView)> {
    let mut core = core.lock().unwrap();
    core.key_down(TrackId(track), &code).then(|| (core.song_view(), core.entry_view()))
}

#[tauri::command]
fn key_up(core: Core, code: String) -> Option<(SongView, EntryView)> {
    let mut core = core.lock().unwrap();
    core.key_up(&code).then(|| (core.song_view(), core.entry_view()))
}

#[tauri::command]
fn release_keys(core: Core) -> SongView {
    let mut core = core.lock().unwrap();
    core.release_keys();
    core.song_view()
}

// ---- Export ----

#[tauri::command]
async fn pick_export_file(app: tauri::AppHandle) -> Option<String> {
    let language = language_of(&app);
    let dialog = app
        .dialog()
        .file()
        .add_filter(Name::WavFiles.render(language), &["wav"])
        .set_file_name(Name::ExportFileName.render(language));
    let path = dialog.blocking_save_file()?.into_path().ok()?;
    let with_extension = if path.extension().is_some() { path } else { path.with_extension("wav") };
    Some(with_extension.display().to_string())
}

#[tauri::command]
fn start_export(core: Core, path: String) -> Result<(), String> {
    core.lock().unwrap().start_export(PathBuf::from(path))
}

#[tauri::command]
fn export_status(core: Core) -> Option<ExportStatus> {
    core.lock().unwrap().export_status()
}

#[tauri::command]
fn clear_export(core: Core) {
    core.lock().unwrap().clear_export();
}

// ---- The self-test build ----

#[cfg(feature = "selftest")]
mod selftest {
    use std::path::PathBuf;

    fn folder() -> PathBuf {
        std::env::temp_dir().join(format!("daw-selftest-{}", std::process::id()))
    }

    #[tauri::command]
    pub fn selftest_folder() -> Result<String, String> {
        std::fs::create_dir_all(folder()).map_err(|e| e.to_string())?;
        Ok(folder().display().to_string())
    }

    #[tauri::command]
    pub fn selftest_mkdir(path: String) -> Result<(), String> {
        std::fs::create_dir_all(path).map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn selftest_finish(report: String, failed: bool) {
        println!("{report}");
        println!("{}", if failed { "SELFTEST FAILED" } else { "selftest passed" });
        let _ = std::fs::remove_dir_all(folder());
        std::process::exit(i32::from(failed));
    }
}

/// Frees what the audio thread has finished with, and saves what's due. Writing happens with the
/// lock released, so saving never makes the interface wait.
fn spawn_housekeeping(core: Arc<Mutex<AppCore>>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(HOUSEKEEPING_EVERY);
            let due = {
                let mut core = core.lock().unwrap();
                core.housekeeping();
                core.take_due_save(Instant::now())
            };
            if let Some((folder, song)) = due {
                let result = file::save(&folder, &song);
                core.lock().unwrap().save_finished(result);
            }
        }
    });
}

fn main() {
    prepare_process();
    let audio = match Engine::start(&Song::default()) {
        Ok(engine) => Audio::On(Box::new(engine)),
        Err(message) => {
            log::warn!("{}", message.render(Language::English));
            Audio::Off { message }
        }
    };
    // The self-test always starts from the system's language and never touches the user's choice.
    let kept = if cfg!(feature = "selftest") { Settings::default() } else { settings::load() };
    let languages = LanguageChoice { system: settings::system_language(), settings: Mutex::new(kept) };
    let mut core = AppCore::new(audio);
    core.set_language(kept.language(languages.system));
    let core = Arc::new(Mutex::new(core));
    spawn_housekeeping(core.clone());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(core)
        .manage(languages)
        .invoke_handler(tauri::generate_handler![
            #[cfg(feature = "selftest")]
            selftest::selftest_folder,
            #[cfg(feature = "selftest")]
            selftest::selftest_mkdir,
            #[cfg(feature = "selftest")]
            selftest::selftest_finish,
            recent_projects,
            pick_folder,
            create_project,
            open_project,
            close_project,
            current_state,
            song_view,
            add_note,
            change_note,
            delete_notes,
            set_tempo,
            set_key,
            set_chord,
            remove_chord,
            add_track,
            rename_track,
            move_track,
            delete_track,
            set_param,
            add_lane,
            remove_lane,
            add_lane_point,
            move_lane_point,
            delete_lane_point,
            starting_sounds,
            choose_sound,
            set_waveform,
            pick_sound_file,
            save_sound,
            load_sound,
            param_defs,
            drum_sounds,
            language,
            set_language,
            begin_gesture,
            end_gesture,
            undo,
            redo,
            describe_pitch,
            transport,
            poll,
            watch_track,
            mix_view,
            eq_curve,
            play,
            stop,
            record,
            seek,
            set_metronome,
            preview_on,
            preview_off,
            set_previews,
            set_entry_mode,
            set_grid,
            set_cursor,
            move_cursor,
            key_down,
            key_up,
            release_keys,
            pick_export_file,
            start_export,
            export_status,
            clear_export,
        ])
        .build(tauri::generate_context!())
        .expect("start the app")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                let core: Core = app.state();
                core.lock().unwrap().flush_save();
            }
        });
}
