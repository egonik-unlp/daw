# Delta Spec: add-daw-core

**Capability:** note-editor
**Change:** add-daw-core

## Purpose

Writing melodies by hand, with guidance that makes up for limited music theory without ever writing anything for the user.

## ADDED Requirements

### Requirement: Mouse note editing
The system SHALL let the user add, move, resize and delete notes with the mouse in a piano roll, snapping to a selectable grid that can be turned off.

#### Scenario: Add and resize a note
- **GIVEN** an empty piano roll with a 1/16 grid
- **WHEN** the user clicks a row and drags the new note's end
- **THEN** a note exists at that pitch and position, with its length snapped to the grid

#### Scenario: Free placement
- **GIVEN** the grid is turned off
- **WHEN** the user places a note between grid lines
- **THEN** the note stays exactly where it was placed

### Requirement: Hearing notes while writing
The system SHALL play a note through its track's actual sound when the note is placed or selected by pitch, and SHALL let the user turn this off.

#### Scenario: Placing a note
- **GIVEN** a track with a synth sound
- **WHEN** the user places a note
- **THEN** that note sounds immediately through that synth sound

### Requirement: Key-locked keyboard entry
The system SHALL provide a mode where the keys `A S D F G H J` play the seven notes of the current key from the root upward, with keys to shift the octave, so that this mode can only produce in-key notes.

#### Scenario: Keys follow the key
- **GIVEN** the song's key is A minor and key-locked mode is on
- **WHEN** the user presses `A`, then `S`, then `D`
- **THEN** the notes A, B and C sound

#### Scenario: Changing the key remaps the keys
- **GIVEN** key-locked mode is on
- **WHEN** the user changes the song's key to D major
- **THEN** pressing `A` plays D, and existing notes do not move

### Requirement: Chromatic keyboard entry
The system SHALL provide a mode where the computer keyboard is laid out like a piano, giving access to all twelve notes.

#### Scenario: Out-of-key note from the keyboard
- **GIVEN** the song's key is C major and chromatic mode is on
- **WHEN** the user presses the key mapped to F♯
- **THEN** F♯ sounds and can be written

### Requirement: Writing with the keyboard
The system SHALL let the user write notes from the keyboard in both ways: while stopped, each key press writes a note at the cursor and advances it; while recording, notes are captured as played and snapped to the grid unless snapping is off.

#### Scenario: Step entry
- **GIVEN** playback is stopped and the cursor is at bar 1 with a 1/8 step
- **WHEN** the user presses three note keys in turn
- **THEN** three consecutive 1/8 notes are written from bar 1

#### Scenario: Played entry
- **GIVEN** recording is on, with a metronome audible
- **WHEN** the user plays a phrase on the keyboard
- **THEN** the phrase is written at the times played, snapped to the grid

### Requirement: Key hints
The system SHALL let the user set a song's key and SHALL visually distinguish in-key rows from out-of-key rows, while still allowing notes on any row.

#### Scenario: Out-of-key note is allowed
- **GIVEN** the key is A minor
- **WHEN** the user places a note on G♯ with the mouse
- **THEN** the note is placed and sounds, and its row remains marked as out of key

### Requirement: Optional chord row
The system SHALL let the user add chords along the song on an optional row. Where a chord is present, the system SHALL mark which rows are chord tones (stable) and which in-key rows are tense over it. Without chords, it SHALL show key hints only.

#### Scenario: Hints change with the chord
- **GIVEN** the key is A minor and bar 1 has an F chord
- **WHEN** the user views bar 1 in the piano roll
- **THEN** F, A and C are marked as stable

#### Scenario: No chords
- **GIVEN** the song has no chord row
- **WHEN** the user writes a melody
- **THEN** only key hints are shown, and nothing asks the user to add chords

### Requirement: Note explanation
The system SHALL show, in plain language, what a selected note is in relation to the current key and any current chord.

#### Scenario: Selecting a note
- **GIVEN** the key is C major and the current chord is C
- **WHEN** the user selects a G
- **THEN** the note is described as the 5th of the key and a stable note over this chord

### Requirement: Note dynamics
The system SHALL give each note an editable strength, since a computer keyboard and mouse cannot capture how hard a note was played.

#### Scenario: Accenting a note
- **GIVEN** a melody whose notes have the default strength
- **WHEN** the user raises the strength of one note
- **THEN** that note sounds stronger on playback and the others are unchanged

### Requirement: No generated notes
The system MUST NOT write, complete or suggest notes on the user's behalf.

#### Scenario: Hints do not place notes
- **GIVEN** a song with a key and chords
- **WHEN** the user works in the piano roll
- **THEN** the only notes present are those the user wrote
