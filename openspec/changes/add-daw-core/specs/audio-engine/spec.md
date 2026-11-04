# Delta Spec: add-daw-core

**Capability:** audio-engine
**Change:** add-daw-core

## Purpose

Producing a song's sound live and reliably: transport, musical time and rendering that is the same in playback and export.

## ADDED Requirements

### Requirement: Linux audio output
The system SHALL play audio on Linux through the JACK API over PipeWire and SHALL show the buffer size, sample rate and output latency in effect. If audio is unavailable, the system SHALL stay usable for editing and SHALL say what is missing.

#### Scenario: Audio server available
- **GIVEN** PipeWire with `pipewire-jack` installed
- **WHEN** the app starts
- **THEN** audio connects to the default output and the buffer size, rate and latency are shown

#### Scenario: Audio server missing
- **GIVEN** no JACK-compatible server can be reached
- **WHEN** the app starts
- **THEN** the app opens, editing works, and a message says audio is off and what to install

### Requirement: Transport
The system SHALL let the user play, stop, return to the start and jump to any position, and SHALL always show the current position in bars and beats.

#### Scenario: Play from a chosen position
- **GIVEN** a song with notes in bars 1 to 8
- **WHEN** the user jumps to bar 5 and presses play
- **THEN** playback starts at bar 5 and the position display advances from there

#### Scenario: Notes do not hang on stop
- **GIVEN** a long note is sounding during playback
- **WHEN** the user stops
- **THEN** the note enters its release and no sound continues beyond it

### Requirement: Musical time
The system SHALL place all notes and automation in bars and beats at one constant tempo and 4/4 time per song, and SHALL let the user change that tempo.

#### Scenario: Changing the tempo keeps the music
- **GIVEN** a melody written at 120 BPM
- **WHEN** the user sets the tempo to 90 BPM
- **THEN** every note stays on the same bar and beat and the song plays slower at the same pitch

### Requirement: Sample-accurate sync
The system SHALL render every track from one clock, so that events at the same musical position start on the same sample across tracks.

#### Scenario: Tracks stay together
- **GIVEN** a melody, a drum part and a second instrument with notes on the same beat
- **WHEN** the song plays through to its end
- **THEN** those notes start on the same sample, with no accumulated drift

### Requirement: Real-time safety
The system's audio callback code MUST NOT allocate memory, take locks or perform I/O. Editing during playback SHALL reach the callback without blocking it, and the system SHALL report any audio dropout to the user.

#### Scenario: Editing during playback
- **GIVEN** a song is playing
- **WHEN** the user adds notes, moves settings and saves
- **THEN** playback continues without dropouts caused by those actions

#### Scenario: Overload is visible
- **GIVEN** the song needs more processing than the machine can deliver in time
- **WHEN** a dropout occurs
- **THEN** a dropout count visible to the user increases

### Requirement: Deterministic rendering
For the same song and sample rate, the system's rendering SHALL NOT depend on buffer size or on whether it runs live or offline.

#### Scenario: Different buffer sizes
- **GIVEN** a song using synth, drums, EQ, compression and automation
- **WHEN** it is rendered offline with buffers of 64 frames and of 1024 frames
- **THEN** the two renders are identical within floating-point tolerance

### Requirement: Immediate note response
The system SHALL start a previewed or played note within 30 ms of the key press or click that triggers it, on this project's reference machine at the requested low-latency buffer size.

#### Scenario: Preview latency is measured
- **GIVEN** the app running on the reference machine
- **WHEN** a note preview is triggered and the time to sound is measured
- **THEN** the measured time is 30 ms or less
