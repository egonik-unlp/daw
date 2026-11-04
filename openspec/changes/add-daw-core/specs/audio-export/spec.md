# Delta Spec: add-daw-core

**Capability:** audio-export
**Change:** add-daw-core

## Purpose

Getting a finished song out of the app as an audio file that sounds the same as it does in playback.

## ADDED Requirements

### Requirement: WAV export
The system SHALL export a song to a stereo 32-bit float WAV at the current project rate, covering from the start of the song to the end of its last sound, including release and decay tails.

#### Scenario: Export a song
- **GIVEN** a song with a melody, drums and a second instrument
- **WHEN** the user exports it to a chosen file
- **THEN** a WAV exists that contains all three parts in sync

#### Scenario: Tails are kept
- **GIVEN** a song whose last note has a long release
- **WHEN** it is exported
- **THEN** the file ends after the release has finished, not when the note ends

### Requirement: Export matches playback
The system SHALL use the same rendering for export as for playback, and SHALL respect the current mute and solo state, levels, EQ, compression and automation.

#### Scenario: Muted track
- **GIVEN** a song with one muted track
- **WHEN** it is exported
- **THEN** the muted track is absent from the file

#### Scenario: Export equals a playback capture
- **GIVEN** a song played from the start and captured inside the engine
- **WHEN** the same song is exported
- **THEN** the capture and the file are identical within floating-point tolerance

### Requirement: Export independent of audio device
The system SHALL export without needing the audio device, faster than real time where the machine allows, and SHALL show progress and report the peak level when it finishes.

#### Scenario: No audio server
- **GIVEN** the audio server is unavailable
- **WHEN** the user exports a song
- **THEN** the export completes and reports its peak level

#### Scenario: Export above full scale
- **GIVEN** a song whose peak exceeds full scale
- **WHEN** it is exported
- **THEN** the samples are kept without clipping in the float file, and the report says the peak is over full scale

#### Scenario: Playback during export
- **GIVEN** a song is exporting
- **WHEN** the user keeps working in the app
- **THEN** playback and editing stay responsive, and the file reflects the song as it was when export started
