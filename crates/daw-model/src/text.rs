//! Every sentence Rust words for the user, in each language the interface speaks. Code that fails
//! or reports something returns a [`Message`] with its details, and whoever shows it renders it in
//! the language of the moment. So a message kept from before a language switch reads in the new one.
//!
//! The language is always passed in, never read from a global: tests render both side by side, and
//! threads that work while the language changes can't pick up half of each.
//!
//! Details that come from elsewhere, like an operating system's I/O error, are shown as they come,
//! after a sentence in the chosen language.

use serde::{Deserialize, Serialize};

use crate::registry::PARAMS;
use crate::song::TrackKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "es")]
    Spanish,
}

impl Language {
    pub const ALL: [Language; 2] = [Self::English, Self::Spanish];

    /// Its BCP 47 tag, which the interface also uses for `<html lang>` and number formatting.
    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
        }
    }

    /// The language for a system's locale tag, such as `es-AR`, `es_ES.UTF-8` or `en-US`: any
    /// Spanish one means Spanish, and anything else English.
    pub fn from_tag(tag: &str) -> Self {
        let primary = tag.split(['-', '_', '.', '@']).next().unwrap_or("");
        if primary.eq_ignore_ascii_case("es") { Self::Spanish } else { Self::English }
    }

    /// Picks between an English and a Spanish text.
    pub fn pick<T>(self, english: T, spanish: T) -> T {
        match self {
            Self::English => english,
            Self::Spanish => spanish,
        }
    }
}

/// Why a song can't be a valid project.
#[derive(Debug, Clone, PartialEq)]
pub enum SongProblem {
    Rate(u32),
    Tuning,
    Key,
    Chord,
    ChordsOutOfOrder,
    SharedTrackId(u32),
    NoteUnusable { track: String },
    SharedNoteId { track: String },
    TwoLanes { track: String },
    /// The setting's id, which this version doesn't have.
    UnknownLaneSetting(String),
    /// The setting's position in the registry.
    LaneOutOfOrder(usize),
    LaneValue(usize),
}

impl SongProblem {
    fn render(&self, language: Language) -> String {
        let label = |setting: usize| PARAMS[setting].text(language).label;
        match (self, language) {
            (Self::Rate(rate), Language::English) => format!("its sample rate of {rate} isn't usable"),
            (Self::Rate(rate), Language::Spanish) => format!("su frecuencia de muestreo de {rate} no sirve"),
            (Self::Tuning, _) => language.pick("its tuning isn't usable", "su afinación no sirve").to_string(),
            (Self::Key, _) => language.pick("its key isn't usable", "su tonalidad no sirve").to_string(),
            (Self::Chord, _) => {
                language.pick("it has a chord that isn't usable", "tiene un acorde que no sirve").to_string()
            }
            (Self::ChordsOutOfOrder, _) => {
                language.pick("its chords are out of order", "sus acordes están desordenados").to_string()
            }
            (Self::SharedTrackId(id), Language::English) => format!("two tracks share the id {id}"),
            (Self::SharedTrackId(id), Language::Spanish) => format!("dos pistas tienen el mismo id {id}"),
            (Self::NoteUnusable { track }, Language::English) => format!("track \"{track}\" has a note that isn't usable"),
            (Self::NoteUnusable { track }, Language::Spanish) => format!("la pista \"{track}\" tiene una nota que no sirve"),
            (Self::SharedNoteId { track }, Language::English) => format!("track \"{track}\" has two notes with one id"),
            (Self::SharedNoteId { track }, Language::Spanish) => {
                format!("la pista \"{track}\" tiene dos notas con el mismo id")
            }
            (Self::TwoLanes { track }, Language::English) => format!("track \"{track}\" has two lanes for one setting"),
            (Self::TwoLanes { track }, Language::Spanish) => {
                format!("la pista \"{track}\" tiene dos carriles para el mismo ajuste")
            }
            (Self::UnknownLaneSetting(id), Language::English) => {
                format!("it automates a setting this version doesn't have ({id})")
            }
            (Self::UnknownLaneSetting(id), Language::Spanish) => {
                format!("automatiza un ajuste que esta versión no tiene ({id})")
            }
            (Self::LaneOutOfOrder(s), Language::English) => format!("the automation of {} is out of order", label(*s)),
            (Self::LaneOutOfOrder(s), Language::Spanish) => format!("la automatización de {} está desordenada", label(*s)),
            (Self::LaneValue(s), Language::English) => {
                format!("the automation of {} has a value that isn't usable", label(*s))
            }
            (Self::LaneValue(s), Language::Spanish) => {
                format!("la automatización de {} tiene un valor que no sirve", label(*s))
            }
        }
    }
}

/// Why a project file couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub enum Damage {
    /// What the JSON reader said, as it said it.
    Unreadable(String),
    Song(SongProblem),
}

/// Why a sound file couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundProblem {
    /// What the JSON reader said, as it said it.
    NotASoundFile(String),
    TooNew,
    UnknownSetting(String),
    ForeignSetting(String),
    UnusableSetting(String),
}

impl SoundProblem {
    fn render(&self, language: Language) -> String {
        match (self, language) {
            (Self::NotASoundFile(e), Language::English) => format!("it isn't a sound file ({e})"),
            (Self::NotASoundFile(e), Language::Spanish) => format!("no es un archivo de sonido ({e})"),
            (Self::TooNew, _) => language
                .pick("it was made by a newer version of this app", "se hizo con una versión más nueva de esta app")
                .to_string(),
            (Self::UnknownSetting(id), Language::English) => format!("it has a setting this version doesn't know ({id})"),
            (Self::UnknownSetting(id), Language::Spanish) => format!("tiene un ajuste que esta versión no conoce ({id})"),
            (Self::ForeignSetting(id), Language::English) => format!("it has a setting that isn't part of a sound ({id})"),
            (Self::ForeignSetting(id), Language::Spanish) => format!("tiene un ajuste que no es parte de un sonido ({id})"),
            (Self::UnusableSetting(id), Language::English) => format!("its {id} setting isn't usable"),
            (Self::UnusableSetting(id), Language::Spanish) => format!("su ajuste {id} no sirve"),
        }
    }
}

/// Which tracks Play will be heard, for [`Message::Plays`].
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    All,
    /// Every track is muted.
    Nothing,
    Only(Vec<String>),
    AllExcept(Vec<String>),
}

impl Heard {
    fn render(&self, language: Language) -> String {
        match (self, language) {
            (Self::All, _) => language.pick("all tracks", "todas las pistas").to_string(),
            (Self::Nothing, _) => language
                .pick("nothing, every track is muted", "nada, todas las pistas están silenciadas")
                .to_string(),
            (Self::Only(names), Language::English) => format!("only {}", names.join(", ")),
            (Self::Only(names), Language::Spanish) => format!("solo {}", names.join(", ")),
            (Self::AllExcept(names), Language::English) => format!("all tracks except {}", names.join(", ")),
            (Self::AllExcept(names), Language::Spanish) => format!("todas las pistas menos {}", names.join(", ")),
        }
    }
}

/// A sentence for the user, with its details. [`Message::render`] words it.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    // ---- Projects ----
    ProjectDamaged(Damage),
    ProjectTooNew { version: u32, supported: u32 },
    NoProject { folder: String, file: &'static str },
    CantRead { path: String, error: String },
    CantUseFolder { folder: String, error: String },
    FolderNotEmpty { folder: String },
    CantWriteTo { folder: String, error: String },
    CantWrite { path: String, error: String },
    SaveFailed { error: String },

    // ---- Sounds ----
    SoundCantLoad { path: String, why: SoundProblem },
    SoundOnInstrumentOnly,
    NoSuchStartingSound { name: String },

    // ---- Export ----
    NothingToExport,
    ExportBusy,

    // ---- Audio ----
    /// The JACK server went away while the app ran.
    AudioServerGone,
    /// The Windows output went away while the app ran.
    AudioOutputGone,
    AudioNoServer { error: String },
    AudioFailed { error: String },
    AudioNoDevice,
    AudioCantOpen { reason: String },
    AudioNeedsFloat,

    // ---- Edits ----
    TrackGone,
    NotAPitch { pitch: u8 },
    NotANote,
    DrumHasNoSound,
    TrackNeedsName,
    NoSuchSetting { id: String },
    /// The setting's position in the registry.
    BadValueFor { setting: usize },
    SettingAutomated { setting: usize },
    LaneGone,
    BadLaneValue,
    PointGone,

    // ---- Status ----
    /// What Play does, or is doing.
    Plays { playing: bool, heard: Heard, bar: u64 },
}

/// Names the app gives things, which then belong to the song or the file system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    /// The first track of a new project.
    FirstTrack,
    /// A new track's name before any number: "Drums", then "Drums 2".
    Track(TrackKind),
    /// A sound saved without a name of its own.
    Sound,
    /// The file dialog's filter for sound files.
    SoundFiles,
    SoundFileName,
    /// The file dialog's filter for exports.
    WavFiles,
    ExportFileName,
}

impl Name {
    pub const ALL: [Name; 8] = [
        Self::FirstTrack,
        Self::Track(TrackKind::Instrument),
        Self::Track(TrackKind::Drums),
        Self::Sound,
        Self::SoundFiles,
        Self::SoundFileName,
        Self::WavFiles,
        Self::ExportFileName,
    ];

    pub fn render(self, language: Language) -> &'static str {
        let (english, spanish) = match self {
            Self::FirstTrack => ("Melody", "Melodía"),
            Self::Track(TrackKind::Instrument) => ("Instrument", "Instrumento"),
            Self::Track(TrackKind::Drums) => ("Drums", "Batería"),
            Self::Sound => ("Sound", "Sonido"),
            Self::SoundFiles => ("Sound", "Sonido"),
            Self::SoundFileName => ("sound.json", "sonido.json"),
            Self::WavFiles => ("WAV audio", "Audio WAV"),
            Self::ExportFileName => ("song.wav", "canción.wav"),
        };
        language.pick(english, spanish)
    }
}

impl Message {
    pub fn render(&self, language: Language) -> String {
        match language {
            Language::English => self.english(),
            Language::Spanish => self.spanish(),
        }
    }

    fn english(&self) -> String {
        let label = |setting: usize| PARAMS[setting].label;
        let en = Language::English;
        match self {
            Self::ProjectDamaged(why) => {
                let why = match why {
                    Damage::Unreadable(e) => e.clone(),
                    Damage::Song(problem) => problem.render(en),
                };
                format!("This project can't be opened because its file is damaged: {why}.")
            }
            Self::ProjectTooNew { version, supported } => format!(
                "This project was saved by a newer version of the app (format {version}, and this version reads up to {supported}). \
                 Update the app to open it. Nothing has been changed."
            ),
            Self::NoProject { folder, file } => format!("{folder} doesn't hold a project: it has no {file}."),
            Self::CantRead { path, error } => format!("{path} can't be read: {error}."),
            Self::CantUseFolder { folder, error } => format!("{folder} can't be used: {error}."),
            Self::FolderNotEmpty { folder } => format!(
                "{folder} isn't empty. A project needs a folder of its own, so nothing else gets mixed up with it."
            ),
            Self::CantWriteTo { folder, error } => format!("{folder} can't be written to: {error}."),
            Self::CantWrite { path, error } => format!("{path} can't be written: {error}."),
            Self::SaveFailed { error } => format!("Your latest changes couldn't be saved: {error}."),

            Self::SoundCantLoad { path, why } => format!("{path} can't be loaded: {}.", why.render(en)),
            Self::SoundOnInstrumentOnly => {
                "A sound goes on an instrument track. A drum track has its own sounds.".to_string()
            }
            Self::NoSuchStartingSound { name } => format!("There's no starting sound called {name}."),

            Self::NothingToExport => "There's nothing to export yet: this song has no notes.".to_string(),
            Self::ExportBusy => "An export is already running.".to_string(),

            Self::AudioServerGone => {
                "Audio stopped because the audio server went away. You can keep writing. Reopen the app to hear your song."
                    .to_string()
            }
            Self::AudioOutputGone => "Audio stopped because the sound output went away. You can keep writing. \
                 Reconnect it and reopen the app to hear your song."
                .to_string(),
            Self::AudioNoServer { error } => format!(
                "Audio is off: no audio server could be reached ({error}). \
                 You can keep writing. To hear your song, install `pipewire-jack` and reopen the app."
            ),
            Self::AudioFailed { error } => format!("Audio is off: {error}"),
            Self::AudioNoDevice => "Audio is off: no speakers or headphones were found. You can keep writing. \
                 Connect an output and reopen the app to hear your song."
                .to_string(),
            Self::AudioCantOpen { reason } => audio_cant_open_english(reason),
            Self::AudioNeedsFloat => audio_cant_open_english("it doesn't take 32-bit float samples"),

            Self::TrackGone => "That track no longer exists.".to_string(),
            Self::NotAPitch { pitch } => format!("{pitch} isn't a note."),
            Self::NotANote => "That isn't a note.".to_string(),
            Self::DrumHasNoSound => "A drum track has no sound for that note.".to_string(),
            Self::TrackNeedsName => "A track needs a name.".to_string(),
            Self::NoSuchSetting { id } => format!("There's no setting called {id}."),
            Self::BadValueFor { setting } => format!("That isn't a value for {}.", label(*setting)),
            Self::SettingAutomated { setting } => format!(
                "{} is automated, so its lane decides. Change the lane, or remove it to set a fixed value here.",
                label(*setting)
            ),
            Self::LaneGone => "That setting has no lane any more.".to_string(),
            Self::BadLaneValue => "That isn't a value this setting can have.".to_string(),
            Self::PointGone => "That point no longer exists.".to_string(),

            Self::Plays { playing: true, heard, bar } => format!("Playing {}, from bar {bar}", heard.render(en)),
            Self::Plays { playing: false, heard, bar } => format!("Plays: {}, from bar {bar}", heard.render(en)),
        }
    }

    fn spanish(&self) -> String {
        let label = |setting: usize| PARAMS[setting].text(Language::Spanish).label;
        let es = Language::Spanish;
        match self {
            Self::ProjectDamaged(why) => {
                let why = match why {
                    Damage::Unreadable(e) => e.clone(),
                    Damage::Song(problem) => problem.render(es),
                };
                format!("Este proyecto no se puede abrir porque su archivo está dañado: {why}.")
            }
            Self::ProjectTooNew { version, supported } => format!(
                "Este proyecto se guardó con una versión más nueva de la app (formato {version}, y esta versión lee hasta el {supported}). \
                 Actualizá la app para abrirlo. No se cambió nada."
            ),
            Self::NoProject { folder, file } => format!("{folder} no contiene un proyecto: no tiene {file}."),
            Self::CantRead { path, error } => format!("No se puede leer {path}: {error}."),
            Self::CantUseFolder { folder, error } => format!("No se puede usar {folder}: {error}."),
            Self::FolderNotEmpty { folder } => format!(
                "{folder} no está vacía. Un proyecto necesita una carpeta propia, así no se mezcla con nada más."
            ),
            Self::CantWriteTo { folder, error } => format!("No se puede escribir en {folder}: {error}."),
            Self::CantWrite { path, error } => format!("No se puede escribir {path}: {error}."),
            Self::SaveFailed { error } => format!("No se pudieron guardar tus últimos cambios: {error}."),

            Self::SoundCantLoad { path, why } => format!("No se puede cargar {path}: {}.", why.render(es)),
            Self::SoundOnInstrumentOnly => {
                "Un sonido va en una pista de instrumento. Una pista de batería tiene sus propios sonidos.".to_string()
            }
            Self::NoSuchStartingSound { name } => format!("No hay ningún sonido inicial llamado {name}."),

            Self::NothingToExport => "Todavía no hay nada para exportar: esta canción no tiene notas.".to_string(),
            Self::ExportBusy => "Ya hay una exportación en curso.".to_string(),

            Self::AudioServerGone => "El sonido se cortó porque el servidor de audio dejó de responder. \
                 Podés seguir escribiendo. Volvé a abrir la app para escuchar tu canción."
                .to_string(),
            Self::AudioOutputGone => "El sonido se cortó porque se desconectó la salida de sonido. \
                 Podés seguir escribiendo. Volvé a conectarla y abrí la app de nuevo para escuchar tu canción."
                .to_string(),
            Self::AudioNoServer { error } => format!(
                "El sonido está apagado: no se pudo conectar con ningún servidor de audio ({error}). \
                 Podés seguir escribiendo. Para escuchar tu canción, instalá `pipewire-jack` y volvé a abrir la app."
            ),
            Self::AudioFailed { error } => format!("El sonido está apagado: {error}"),
            Self::AudioNoDevice => "El sonido está apagado: no se encontraron parlantes ni auriculares. \
                 Podés seguir escribiendo. Conectá una salida y volvé a abrir la app para escuchar tu canción."
                .to_string(),
            Self::AudioCantOpen { reason } => audio_cant_open_spanish(reason),
            Self::AudioNeedsFloat => audio_cant_open_spanish("no acepta muestras de 32 bits en coma flotante"),

            Self::TrackGone => "Esa pista ya no existe.".to_string(),
            Self::NotAPitch { pitch } => format!("{pitch} no es una nota."),
            Self::NotANote => "Eso no es una nota.".to_string(),
            Self::DrumHasNoSound => "Una pista de batería no tiene un sonido para esa nota.".to_string(),
            Self::TrackNeedsName => "Una pista necesita un nombre.".to_string(),
            Self::NoSuchSetting { id } => format!("No hay ningún ajuste llamado {id}."),
            Self::BadValueFor { setting } => format!("Ese no es un valor para {}.", label(*setting)),
            Self::SettingAutomated { setting } => format!(
                "{} está automatizado, así que lo decide su carril. Cambiá el carril, o sacalo para poner un valor fijo acá.",
                label(*setting)
            ),
            Self::LaneGone => "Ese ajuste ya no tiene carril.".to_string(),
            Self::BadLaneValue => "Ese ajuste no puede tener ese valor.".to_string(),
            Self::PointGone => "Ese punto ya no existe.".to_string(),

            Self::Plays { playing: true, heard, bar } => {
                format!("Sonando: {}, desde el compás {bar}", heard.render(es))
            }
            Self::Plays { playing: false, heard, bar } => {
                format!("Va a sonar: {}, desde el compás {bar}", heard.render(es))
            }
        }
    }

    /// One of every message and every kind of detail, for the completeness tests.
    pub fn examples() -> Vec<Message> {
        let path = || "/home/a/song".to_string();
        let error = || "e".to_string();
        let track = || "Lead".to_string();
        let mut all = vec![
            Self::ProjectDamaged(Damage::Unreadable(error())),
            Self::ProjectTooNew { version: 9, supported: 1 },
            Self::NoProject { folder: path(), file: crate::file::FILE_NAME },
            Self::CantRead { path: path(), error: error() },
            Self::CantUseFolder { folder: path(), error: error() },
            Self::FolderNotEmpty { folder: path() },
            Self::CantWriteTo { folder: path(), error: error() },
            Self::CantWrite { path: path(), error: error() },
            Self::SaveFailed { error: error() },
            Self::SoundOnInstrumentOnly,
            Self::NoSuchStartingSound { name: "x".to_string() },
            Self::NothingToExport,
            Self::ExportBusy,
            Self::AudioServerGone,
            Self::AudioOutputGone,
            Self::AudioNoServer { error: error() },
            Self::AudioFailed { error: error() },
            Self::AudioNoDevice,
            Self::AudioCantOpen { reason: error() },
            Self::AudioNeedsFloat,
            Self::TrackGone,
            Self::NotAPitch { pitch: 200 },
            Self::NotANote,
            Self::DrumHasNoSound,
            Self::TrackNeedsName,
            Self::NoSuchSetting { id: "x".to_string() },
            Self::BadValueFor { setting: 0 },
            Self::SettingAutomated { setting: 0 },
            Self::LaneGone,
            Self::BadLaneValue,
            Self::PointGone,
        ];
        let problems = [
            SongProblem::Rate(7),
            SongProblem::Tuning,
            SongProblem::Key,
            SongProblem::Chord,
            SongProblem::ChordsOutOfOrder,
            SongProblem::SharedTrackId(2),
            SongProblem::NoteUnusable { track: track() },
            SongProblem::SharedNoteId { track: track() },
            SongProblem::TwoLanes { track: track() },
            SongProblem::UnknownLaneSetting("x".to_string()),
            SongProblem::LaneOutOfOrder(0),
            SongProblem::LaneValue(0),
        ];
        all.extend(problems.into_iter().map(|p| Self::ProjectDamaged(Damage::Song(p))));
        let sound_problems = [
            SoundProblem::NotASoundFile(error()),
            SoundProblem::TooNew,
            SoundProblem::UnknownSetting("x".to_string()),
            SoundProblem::ForeignSetting("x".to_string()),
            SoundProblem::UnusableSetting("x".to_string()),
        ];
        all.extend(sound_problems.into_iter().map(|why| Self::SoundCantLoad { path: path(), why }));
        let heard = [Heard::All, Heard::Nothing, Heard::Only(vec![track()]), Heard::AllExcept(vec![track()])];
        for playing in [true, false] {
            all.extend(heard.iter().map(|h| Self::Plays { playing, heard: h.clone(), bar: 3 }));
        }
        all
    }
}

fn audio_cant_open_english(reason: &str) -> String {
    format!(
        "Audio is off: the sound output couldn't be opened ({reason}). You can keep writing. \
         Close other apps that use sound and reopen the app."
    )
}

fn audio_cant_open_spanish(reason: &str) -> String {
    format!(
        "El sonido está apagado: no se pudo abrir la salida de sonido ({reason}). Podés seguir escribiendo. \
         Cerrá otras apps que usen sonido y volvé a abrir la app."
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::mem::discriminant;

    use super::*;

    /// Lists every variant, so adding one without an example here doesn't compile.
    fn variant(m: &Message) -> &'static str {
        match m {
            Message::ProjectDamaged(_) => "ProjectDamaged",
            Message::ProjectTooNew { .. } => "ProjectTooNew",
            Message::NoProject { .. } => "NoProject",
            Message::CantRead { .. } => "CantRead",
            Message::CantUseFolder { .. } => "CantUseFolder",
            Message::FolderNotEmpty { .. } => "FolderNotEmpty",
            Message::CantWriteTo { .. } => "CantWriteTo",
            Message::CantWrite { .. } => "CantWrite",
            Message::SaveFailed { .. } => "SaveFailed",
            Message::SoundCantLoad { .. } => "SoundCantLoad",
            Message::SoundOnInstrumentOnly => "SoundOnInstrumentOnly",
            Message::NoSuchStartingSound { .. } => "NoSuchStartingSound",
            Message::NothingToExport => "NothingToExport",
            Message::ExportBusy => "ExportBusy",
            Message::AudioServerGone => "AudioServerGone",
            Message::AudioOutputGone => "AudioOutputGone",
            Message::AudioNoServer { .. } => "AudioNoServer",
            Message::AudioFailed { .. } => "AudioFailed",
            Message::AudioNoDevice => "AudioNoDevice",
            Message::AudioCantOpen { .. } => "AudioCantOpen",
            Message::AudioNeedsFloat => "AudioNeedsFloat",
            Message::TrackGone => "TrackGone",
            Message::NotAPitch { .. } => "NotAPitch",
            Message::NotANote => "NotANote",
            Message::DrumHasNoSound => "DrumHasNoSound",
            Message::TrackNeedsName => "TrackNeedsName",
            Message::NoSuchSetting { .. } => "NoSuchSetting",
            Message::BadValueFor { .. } => "BadValueFor",
            Message::SettingAutomated { .. } => "SettingAutomated",
            Message::LaneGone => "LaneGone",
            Message::BadLaneValue => "BadLaneValue",
            Message::PointGone => "PointGone",
            Message::Plays { .. } => "Plays",
        }
    }

    const VARIANTS: usize = 33;

    #[test]
    fn every_message_has_an_example() {
        let examples = Message::examples();
        let seen: HashSet<_> = examples.iter().map(discriminant).collect();
        let names: HashSet<_> = examples.iter().map(variant).collect();
        assert_eq!(seen.len(), VARIANTS, "an example is missing among {names:?}");
    }

    #[test]
    fn every_message_reads_in_both_languages() {
        for m in Message::examples() {
            let (en, es) = (m.render(Language::English), m.render(Language::Spanish));
            assert!(!en.trim().is_empty() && !es.trim().is_empty(), "{m:?}");
            assert_ne!(en, es, "{} has the same text in both languages: {en}", variant(&m));
        }
    }

    #[test]
    fn every_name_reads_in_both_languages() {
        for name in Name::ALL {
            let (en, es) = (name.render(Language::English), name.render(Language::Spanish));
            assert!(!en.is_empty() && !es.is_empty(), "{name:?}");
            assert_ne!(en, es, "{name:?}");
        }
    }

    #[test]
    fn any_spanish_tag_means_spanish() {
        for tag in ["es", "es-AR", "es_ES.UTF-8", "ES-mx", "es-419", "es@euro"] {
            assert_eq!(Language::from_tag(tag), Language::Spanish, "{tag}");
        }
        for tag in ["en-US", "fr-FR", "pt_BR.UTF-8", "C", "POSIX", "", "est", "eu-ES"] {
            assert_eq!(Language::from_tag(tag), Language::English, "{tag}");
        }
    }

    #[test]
    fn a_language_is_stored_by_its_code() {
        assert_eq!(serde_json::to_string(&Language::Spanish).unwrap(), "\"es\"");
        assert_eq!(serde_json::from_str::<Language>("\"en\"").unwrap(), Language::English);
        for language in Language::ALL {
            assert_eq!(serde_json::to_string(&language).unwrap(), format!("\"{}\"", language.code()));
        }
    }

    #[test]
    fn a_message_kept_from_before_a_switch_reads_in_the_new_language() {
        let kept = Message::SaveFailed { error: "disco lleno".to_string() };
        assert!(kept.render(Language::English).starts_with("Your latest changes"));
        assert!(kept.render(Language::Spanish).starts_with("No se pudieron guardar"));
    }
}
