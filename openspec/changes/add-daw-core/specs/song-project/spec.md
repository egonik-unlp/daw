# Delta Spec: add-daw-core

**Capability:** song-project
**Change:** add-daw-core

## Purpose

Keeping a song safe: a self-contained project that saves itself, reopens exactly, and lets edits be undone.

## ADDED Requirements

### Requirement: Project folder
The system SHALL let the user create a project in an empty folder and open an existing project folder, and SHALL keep everything the project needs inside that folder.

#### Scenario: Create a project
- **GIVEN** an empty folder
- **WHEN** the user creates a new project there
- **THEN** the folder holds a project file and the app shows an empty song

#### Scenario: Moving a project
- **GIVEN** a saved project
- **WHEN** its folder is moved and then opened from the new location
- **THEN** it opens unchanged

### Requirement: Continuous saving
The system SHALL save changes without an explicit save action, and SHALL write the project so that an interrupted save cannot damage the last good version.

#### Scenario: Unexpected exit
- **GIVEN** the user has been editing a song
- **WHEN** the app exits unexpectedly
- **THEN** on reopening, the song contains the edits from up to shortly before the exit

### Requirement: Faithful reopen
Reopening a project SHALL restore the tracks, notes and strengths, drum parts, sounds, mixing settings, automation, tempo, key and chords exactly as they were saved.

#### Scenario: Reopened song renders the same
- **GIVEN** a song using every feature
- **WHEN** it is exported, the project is closed and reopened, and it is exported again
- **THEN** the two WAV files are identical

### Requirement: Readable errors on open
The system SHALL refuse to open a damaged project or one from a newer format version, SHALL say why, and SHALL leave the project's files unchanged. Project files SHALL carry a format version.

#### Scenario: Newer project version
- **GIVEN** a project written by a newer version of the app
- **WHEN** the user opens it
- **THEN** the app explains that it needs a newer version and changes nothing

### Requirement: Undo and redo
The system SHALL let the user undo and redo edits to notes, drum parts, tracks, sounds, mixing settings, automation, tempo, key and chords, through a session.

#### Scenario: Undoing a deletion
- **GIVEN** the user deleted a phrase's notes
- **WHEN** the user undoes
- **THEN** the notes return exactly as they were, and redo removes them again
