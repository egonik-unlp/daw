# Delta Spec: add-daw-core

**Capability:** instrument-synth
**Change:** add-daw-core

## Purpose

A melodic synth that someone without production experience can shape by ear, with more detail available only when they ask for it.

## ADDED Requirements

### Requirement: Polyphonic synth
The system SHALL play each instrument track's notes through a built-in synth that can sound several notes at once, without external plugins.

#### Scenario: Overlapping notes
- **GIVEN** two notes that overlap in time on one track
- **WHEN** the song plays
- **THEN** both notes are heard for the whole of their overlap

### Requirement: Starting sounds
The system SHALL offer a small set of named starting sounds, and SHALL let the user save a sound to a file and load one from a file.

#### Scenario: Choosing a starting sound
- **GIVEN** a new instrument track
- **WHEN** the user picks a starting sound
- **THEN** the track's notes play with it and all its settings can still be edited

#### Scenario: Loading a saved sound
- **GIVEN** a sound file saved earlier or produced by the sound-matching prototype
- **WHEN** the user loads it onto a track
- **THEN** the track plays with exactly those settings

### Requirement: Macro controls
The system SHALL open every synth on four macro controls, named Bright, Body, Punch and Motion, each described in plain language, and SHALL NOT require any other control to get a usable sound.

#### Scenario: First view
- **GIVEN** a synth the user has not opened before
- **WHEN** the user opens it
- **THEN** only the starting sound and the four macros are visible, with a way to show more

#### Scenario: Macro changes the sound
- **GIVEN** a note playing
- **WHEN** the user moves Bright up
- **THEN** the note becomes audibly brighter without clicks

### Requirement: Layered detail
The system SHALL offer deeper levels on demand: first the harmonics, loudness over time and brightness over time; then oscillator, filter, envelope and LFO settings under their standard names; then all remaining settings. All levels SHALL be views of the same settings.

#### Scenario: Levels stay in step
- **GIVEN** the harmonics level is open
- **WHEN** the user moves the Bright macro
- **THEN** the affected settings visibly move at the same time

#### Scenario: Detail stays closed
- **GIVEN** the user opened a deeper level on one track
- **WHEN** the user opens a synth on a track they have not expanded
- **THEN** that synth opens at the macro level

### Requirement: Macros respect deeper edits
The system SHALL treat a macro as a relative adjustment, so moving a macro SHALL keep the user's deeper edits as its starting point rather than overwrite them.

#### Scenario: Macro after a manual edit
- **GIVEN** the user has manually lowered a specific harmonic
- **WHEN** the user moves Body
- **THEN** the manual edit is still reflected in the result, and moving Body back restores the same settings

### Requirement: Plain language
The system SHALL give each control a short plain-language description, and SHALL show the standard production term alongside it so the user can learn the vocabulary.

#### Scenario: Learning a term
- **GIVEN** the envelope level is open
- **WHEN** the user points at the Release control
- **THEN** a description says it sets how long a note takes to fade after it ends

### Requirement: Headless rendering
The system SHALL be able to render the synth from a sound's settings without the app's interface, using the same code as live playback.

#### Scenario: Rendering outside the app
- **GIVEN** a sound's settings and a note
- **WHEN** they are rendered by a tool outside the app
- **THEN** the result matches the app's rendering of that note within floating-point tolerance
