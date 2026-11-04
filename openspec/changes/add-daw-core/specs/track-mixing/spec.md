# Delta Spec: add-daw-core

**Capability:** track-mixing
**Change:** add-daw-core

## Purpose

Combining several instruments into a song and balancing them with level, EQ and compression, explained for someone new to mixing.

## ADDED Requirements

### Requirement: Multiple tracks
The system SHALL let a song hold multiple instrument and drum tracks, and SHALL let the user add, name, reorder and delete them, asking for confirmation before deleting a track that has content.

#### Scenario: Building a song
- **GIVEN** a new project
- **WHEN** the user adds a melody track, a drum track and a second instrument track
- **THEN** all three appear on one timeline and play together

#### Scenario: Deleting a track with notes
- **GIVEN** a track containing notes
- **WHEN** the user deletes it
- **THEN** the app asks first, and the deletion can be undone

### Requirement: Level, mute and solo
The system SHALL give each track a level, mute and solo, and SHALL show a level meter per track and for the whole song. When any track is soloed, only soloed tracks SHALL be heard.

#### Scenario: Solo overrides mute
- **GIVEN** track A is muted and track B is unmuted
- **WHEN** the user solos track A
- **THEN** only track A is heard

#### Scenario: Clipping is shown
- **GIVEN** the whole song's level exceeds full scale
- **WHEN** it plays
- **THEN** the song meter shows that it went over

### Requirement: Per-track EQ
The system SHALL offer an EQ on each track that shows its frequency curve over the track's live spectrum, and that can be bypassed. It SHALL describe in plain language what each region does.

#### Scenario: Cutting low frequencies
- **GIVEN** a track with low-frequency energy
- **WHEN** the user lowers the curve below 100 Hz
- **THEN** the spectrum and the sound show less energy there

#### Scenario: Bypass
- **GIVEN** a track with an active EQ
- **WHEN** the user bypasses it
- **THEN** the track sounds as it did without EQ, and the settings are kept

### Requirement: Per-track compression
The system SHALL offer a compressor on each track with a display of how much it is currently reducing the level, and that can be bypassed. It SHALL describe in plain language what its controls do.

#### Scenario: Taming peaks
- **GIVEN** a track with notes of uneven strength
- **WHEN** the user enables compression with a threshold below the peaks
- **THEN** the reduction display moves on the loud notes and the difference between loud and quiet notes shrinks

### Requirement: Playback and export match
The system SHALL apply EQ and compression identically in playback and in export.

#### Scenario: Compressor state at the start
- **GIVEN** a song with compression on a track, played from the start
- **WHEN** the same song is exported
- **THEN** the render from the start of playback and the exported audio are identical within floating-point tolerance
