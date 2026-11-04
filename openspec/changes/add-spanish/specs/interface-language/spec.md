# Delta Spec: add-spanish

**Capability:** interface-language
**Change:** add-spanish

## Purpose

Letting people use the app in their own language: which language the interface speaks, how it is chosen, and what changes with it.

## ADDED Requirements

### Requirement: Language choice
The system SHALL offer its interface in English and in Spanish. On first start it SHALL use Spanish when the system's language is Spanish, and English otherwise. The system SHALL let the user choose the language in a setting, SHALL remember that choice for later sessions, and SHALL let the user go back to following the system.

#### Scenario: Spanish system on first start
- **GIVEN** a machine whose language is Spanish, on which the app has never been opened
- **WHEN** the app starts
- **THEN** the interface is in Spanish

#### Scenario: Another system language
- **GIVEN** a machine whose language is neither English nor Spanish
- **WHEN** the app starts for the first time
- **THEN** the interface is in English

#### Scenario: The choice is remembered
- **GIVEN** a Spanish system on which the user has chosen English
- **WHEN** the app is closed and opened again
- **THEN** the interface is in English

### Requirement: Switching language keeps the work
Changing the language SHALL take effect across the whole interface at once, and SHALL NOT change the song, the open project, the selection, the undo history or playback.

#### Scenario: Switching while playing
- **GIVEN** a song playing with notes selected and edits that can be undone
- **WHEN** the user switches from English to Spanish
- **THEN** every text is in Spanish, playback continues from where it was, the same notes are selected, and undo still undoes the last edit

### Requirement: Complete text in both languages
Every text the system shows or announces SHALL exist in both English and Spanish: labels, buttons, titles, hints, dialogs, messages, setting labels and descriptions, macro, starting sound and drum sound names, and screen-reader announcements and names. Text the user typed SHALL be shown as typed. The Spanish text SHALL be Rioplatense, addressing the user as vos, and SHALL follow the same plain-language rules as the English text.

#### Scenario: No English in Spanish
- **GIVEN** the interface in Spanish
- **WHEN** the user goes through the main flow: start a project, write a melody, add a drum track, mix, automate, save and export
- **THEN** no English text appears apart from proper names and what the user typed

#### Scenario: Missing text is caught
- **GIVEN** a text added in one language only
- **WHEN** the project's checks run
- **THEN** they fail and name the missing text

#### Scenario: Messages in the chosen language
- **GIVEN** the interface in Spanish
- **WHEN** a save fails, an export ends or audio is off
- **THEN** the message is in Spanish

### Requirement: Spanish musical names
In Spanish, the system SHALL name notes Do, Re, Mi, Fa, Sol, La and Si, with sharps and flats as in the key's spelling (for example Fa♯, Si♭), and with octaves numbered as in English, so that middle C is Do4. Keys SHALL be named like "La menor" and "Mi♭ mayor", and chords like "Do", "Lam" and "Sidim". This SHALL hold wherever a note, key or chord is shown or announced.

#### Scenario: Piano roll in Spanish
- **GIVEN** the interface in Spanish and a song in C major
- **WHEN** the piano roll shows middle C and the G above it
- **THEN** they read "Do4" and "Sol4"

#### Scenario: Key and chord names
- **GIVEN** the interface in Spanish
- **WHEN** the song is in A minor with an A minor chord in the chord row
- **THEN** the key reads "La menor" and the chord reads "Lam"

#### Scenario: Announced note
- **GIVEN** the interface in Spanish and a screen reader running
- **WHEN** the user writes an F♯ above middle C with the keyboard, in G major
- **THEN** the announcement names it "Fa♯4"

### Requirement: Spanish setting terms
In Spanish, each setting SHALL show a plain Spanish label with the Spanish technical term beside it, and a Spanish description of what it does to the sound.

#### Scenario: A setting in Spanish
- **GIVEN** the interface in Spanish
- **WHEN** the user looks at the amplitude envelope's attack setting
- **THEN** it shows a plain Spanish label, the term "ataque" beside it, and a Spanish description

### Requirement: Language-free files
Project files and sound files SHALL NOT depend on the language the interface was in when they were written. A starting sound SHALL be recognised in a project whichever language the project was saved in, including projects written before Spanish existed.

#### Scenario: Saved in Spanish, opened in English
- **GIVEN** a project saved with the interface in Spanish, with a track using a starting sound
- **WHEN** it is opened with the interface in English
- **THEN** it opens unchanged, and the track shows the starting sound's English name

#### Scenario: An older project in Spanish
- **GIVEN** a project saved before this change, with a track using the starting sound "Warm pluck"
- **WHEN** it is opened with the interface in Spanish
- **THEN** the track shows that sound's Spanish name and sounds the same
