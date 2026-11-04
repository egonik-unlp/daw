//! The project folder: one `project.json` holding everything, so moving the folder is safe. A save
//! goes through a temporary file and a rename ([`replace`]), so an interrupted save can't damage the
//! last good version. Every error here is written to be shown to the user as it is.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::song::Song;
use crate::text::{Damage, Language, Message};

pub const FORMAT_VERSION: u32 = 1;
pub const FILE_NAME: &str = "project.json";
const TEMPORARY_NAME: &str = ".project.json.saving";

#[derive(Serialize)]
struct ProjectOut<'a> {
    format_version: u32,
    song: &'a Song,
}

#[derive(Deserialize)]
struct VersionOnly {
    format_version: u32,
}

#[derive(Deserialize)]
struct ProjectIn {
    song: Song,
}

pub fn to_json(song: &Song) -> String {
    let project = ProjectOut { format_version: FORMAT_VERSION, song };
    serde_json::to_string_pretty(&project).expect("a song always serializes")
}

/// Reads a project's text, checking its version before looking at anything else in it.
pub fn from_json(text: &str) -> Result<Song, Message> {
    let unreadable = |e: serde_json::Error| Message::ProjectDamaged(Damage::Unreadable(e.to_string()));
    let version: VersionOnly = serde_json::from_str(text).map_err(unreadable)?;
    if version.format_version > FORMAT_VERSION {
        return Err(Message::ProjectTooNew { version: version.format_version, supported: FORMAT_VERSION });
    }
    let project: ProjectIn = serde_json::from_str(text).map_err(unreadable)?;
    match project.song.problem() {
        Some(problem) => Err(Message::ProjectDamaged(Damage::Song(problem))),
        None => Ok(project.song),
    }
}

/// Saves `song` so that a crash at any moment leaves either the old file or the new one, whole.
pub fn save(folder: &Path, song: &Song) -> std::io::Result<()> {
    let temporary = folder.join(TEMPORARY_NAME);
    File::create(&temporary)?.write_all(to_json(song).as_bytes())?;
    replace(&temporary, &folder.join(FILE_NAME))
}

/// How long to wait before each new try when another program holds the file: about 0.6 s in all.
const RETRY_WAITS: [Duration; 5] = [
    Duration::from_millis(20),
    Duration::from_millis(40),
    Duration::from_millis(80),
    Duration::from_millis(160),
    Duration::from_millis(320),
];

/// Puts the finished `temporary` file in place of `destination`, so that a crash at any moment
/// leaves one or the other whole. The temporary file's contents reach the disk first. If another
/// program briefly holds either file, as virus scanners and search indexers do on Windows, this
/// tries again a few times before giving up.
pub fn replace(temporary: &Path, destination: &Path) -> std::io::Result<()> {
    // Opened for writing, because Windows only flushes a file through a handle that can write.
    fs::OpenOptions::new().write(true).open(temporary)?.sync_all()?;
    retrying(|| platform::rename(temporary, destination), platform::is_held, std::thread::sleep)?;
    platform::sync_folder_of(destination)
}

/// Runs `attempt`, and again after each of [`RETRY_WAITS`] while it fails with an error that
/// `is_held` says should pass.
fn retrying(
    mut attempt: impl FnMut() -> std::io::Result<()>,
    is_held: impl Fn(&std::io::Error) -> bool,
    mut wait: impl FnMut(Duration),
) -> std::io::Result<()> {
    let mut waits = RETRY_WAITS.iter();
    loop {
        match attempt() {
            Err(e) if is_held(&e) => match waits.next() {
                Some(&pause) => wait(pause),
                None => return Err(e),
            },
            result => return result,
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::fs::{self, File};
    use std::path::Path;

    pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
        fs::rename(from, to)
    }

    /// Nothing holds files against a rename here.
    pub fn is_held(_: &std::io::Error) -> bool {
        false
    }

    /// The rename itself only survives a crash once the folder is on disk.
    pub fn sync_folder_of(path: &Path) -> std::io::Result<()> {
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        File::open(folder)?.sync_all()
    }
}

#[cfg(windows)]
mod platform {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION};
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW};

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    /// Replaces `to`, and returns only once the change is on disk.
    pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
        let (from, to) = (wide(from), wide(to));
        // SAFETY: both are NUL-terminated wide strings that outlive the call.
        let moved = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) };
        if moved == 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
    }

    /// Another program has one of the files open in a way that blocks replacing it.
    pub fn is_held(e: &std::io::Error) -> bool {
        [ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION]
            .iter()
            .any(|&code| e.raw_os_error() == Some(code as i32))
    }

    /// NTFS journals the rename, and `MOVEFILE_WRITE_THROUGH` waited for it; Windows can't open a
    /// folder to flush it the way Linux does.
    pub fn sync_folder_of(_: &Path) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn open(folder: &Path) -> Result<Song, Message> {
    let path = folder.join(FILE_NAME);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(Message::NoProject { folder: folder.display().to_string(), file: FILE_NAME });
        }
        Err(e) => return Err(Message::CantRead { path: path.display().to_string(), error: e.to_string() }),
    };
    from_json(&text)
}

/// Creates a new project in an empty folder, and returns its song. Its first track is named in
/// `language`, and is the user's to rename like any other.
pub fn create(folder: &Path, language: Language) -> Result<Song, Message> {
    let shown = || folder.display().to_string();
    let mut entries = fs::read_dir(folder).map_err(|e| Message::CantUseFolder { folder: shown(), error: e.to_string() })?;
    if entries.next().is_some() {
        return Err(Message::FolderNotEmpty { folder: shown() });
    }
    let song = Song::new_project(language);
    save(folder, &song).map_err(|e| Message::CantWriteTo { folder: shown(), error: e.to_string() })?;
    Ok(song)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    use super::*;

    fn held() -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, "held")
    }

    #[test]
    fn a_briefly_held_file_is_retried_until_it_works() {
        let mut tries = 0;
        let mut waited = Vec::new();
        let result = retrying(
            || {
                tries += 1;
                if tries < 3 { Err(held()) } else { Ok(()) }
            },
            |e| e.kind() == std::io::ErrorKind::PermissionDenied,
            |d| waited.push(d),
        );
        assert!(result.is_ok());
        assert_eq!(tries, 3);
        assert_eq!(waited, RETRY_WAITS[..2]);
    }

    #[test]
    fn a_file_held_for_good_gives_up_with_the_error() {
        let mut tries = 0;
        let result = retrying(
            || {
                tries += 1;
                Err(held())
            },
            |_| true,
            |_| {},
        );
        assert_eq!(result.unwrap_err().to_string(), "held");
        assert_eq!(tries, RETRY_WAITS.len() + 1);
    }

    #[test]
    fn other_errors_are_not_retried() {
        let mut tries = 0;
        let result = retrying(
            || {
                tries += 1;
                Err(std::io::Error::other("disk full"))
            },
            |e| e.kind() == std::io::ErrorKind::PermissionDenied,
            |_| panic!("no waiting"),
        );
        assert!(result.is_err());
        assert_eq!(tries, 1);
    }

    #[test]
    fn replace_puts_the_new_file_in_place() {
        let folder = Folder::new();
        let (temporary, destination) = (folder.0.join("a.saving"), folder.0.join("a.json"));
        fs::write(&destination, "old").unwrap();
        fs::write(&temporary, "new").unwrap();
        replace(&temporary, &destination).unwrap();
        assert_eq!(fs::read_to_string(&destination).unwrap(), "new");
        assert!(!temporary.exists());
    }
    use crate::registry::index;
    use crate::song::{Key, Mode, Note, NoteId, Track, TrackId, TrackKind};
    use crate::time::Tempo;

    /// A fresh folder that goes away with the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Relaxed);
            let path = std::env::temp_dir().join(format!("daw-file-test-{}-{n}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn full_song() -> Song {
        let mut track = Track::new(TrackId(4), "Lead", TrackKind::Instrument);
        track.params.set(index::FILTER_CUTOFF, 1234.5);
        track.params.set(index::LFO_RATE, 0.3333);
        track.notes.push(Note {
            id: NoteId(9),
            pitch: 61,
            start: 12345,
            len: 77,
            strength: 1.0 / 3.0,
        });
        Song {
            tempo: Tempo::from_bpm(118.97),
            key: Key { root: 10, mode: Mode::Minor },
            tuning_a4_hz: 443.3,
            tracks: vec![Arc::new(track)],
            ..Song::default()
        }
    }

    #[test]
    fn a_project_reopens_exactly() {
        let folder = Folder::new();
        let song = full_song();
        save(&folder.0, &song).unwrap();
        assert_eq!(open(&folder.0).unwrap(), song);
    }

    #[test]
    fn a_moved_folder_opens_unchanged() {
        let folder = Folder::new();
        let song = full_song();
        save(&folder.0, &song).unwrap();
        let moved = folder.0.with_extension("moved");
        fs::rename(&folder.0, &moved).unwrap();
        assert_eq!(open(&moved).unwrap(), song);
        fs::rename(&moved, &folder.0).unwrap();
    }

    #[test]
    fn a_new_project_needs_an_empty_folder() {
        let folder = Folder::new();
        let song = create(&folder.0, Language::English).unwrap();
        assert_eq!(open(&folder.0).unwrap(), song);
        let e = create(&folder.0, Language::English).unwrap_err().render(Language::English);
        assert!(e.contains("isn't empty"), "{e}");
    }

    #[test]
    fn saving_leaves_no_temporary_file_behind() {
        let folder = Folder::new();
        save(&folder.0, &full_song()).unwrap();
        let names: Vec<_> = fs::read_dir(&folder.0).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, [FILE_NAME]);
    }

    #[test]
    fn a_save_interrupted_before_the_rename_leaves_the_last_good_version() {
        let folder = Folder::new();
        let song = full_song();
        save(&folder.0, &song).unwrap();
        // What a crash during a save leaves: half a temporary file.
        fs::write(folder.0.join(TEMPORARY_NAME), &to_json(&song)[..40]).unwrap();
        assert_eq!(open(&folder.0).unwrap(), song);
        // And the next save recovers from it.
        save(&folder.0, &song).unwrap();
        assert!(!folder.0.join(TEMPORARY_NAME).exists());
    }

    #[test]
    fn a_newer_version_is_refused_and_left_alone() {
        let folder = Folder::new();
        let future = r#"{"format_version": 999, "song": {"something": "from the future"}}"#;
        fs::write(folder.0.join(FILE_NAME), future).unwrap();
        let e = open(&folder.0).unwrap_err().render(Language::English);
        assert!(e.contains("newer version"), "{e}");
        assert_eq!(fs::read_to_string(folder.0.join(FILE_NAME)).unwrap(), future);
    }

    #[test]
    fn a_damaged_file_is_refused_and_left_alone() {
        let folder = Folder::new();
        let text = to_json(&full_song());
        let cut = &text[..text.len() / 2];
        fs::write(folder.0.join(FILE_NAME), cut).unwrap();
        let e = open(&folder.0).unwrap_err().render(Language::English);
        assert!(e.contains("damaged"), "{e}");
        assert_eq!(fs::read_to_string(folder.0.join(FILE_NAME)).unwrap(), cut);
    }

    #[test]
    fn well_formed_nonsense_is_refused_too() {
        let mut song = full_song();
        song.rate = 7;
        let e = from_json(&to_json(&song)).unwrap_err().render(Language::English);
        assert!(e.contains("damaged") && e.contains("sample rate"), "{e}");
    }

    #[test]
    fn a_folder_without_a_project_says_so() {
        let folder = Folder::new();
        let e = open(&folder.0).unwrap_err().render(Language::English);
        assert!(e.contains("doesn't hold a project"), "{e}");
    }

    #[test]
    fn the_file_carries_its_version() {
        assert!(to_json(&full_song()).contains(&format!("\"format_version\": {FORMAT_VERSION}")));
    }

    #[test]
    fn a_new_project_names_its_first_track_in_the_language_of_the_moment() {
        let folder = Folder::new();
        let song = create(&folder.0, Language::Spanish).unwrap();
        assert_eq!(song.tracks[0].name, "Melodía");
    }

    #[test]
    fn a_problem_reads_in_spanish_too() {
        let folder = Folder::new();
        let e = open(&folder.0).unwrap_err().render(Language::Spanish);
        assert!(e.contains("no contiene un proyecto"), "{e}");
    }
}
