# Delta Spec: add-windows-audio

**Capability:** audio-engine
**Change:** add-windows-audio

## ADDED Requirements

### Requirement: Windows audio output
The system SHALL play audio on Windows through the default output device in shared mode, and SHALL show the buffer size, sample rate and output latency in effect. If no output can be opened, the system SHALL stay usable for editing and SHALL say in plain language what is wrong. If the output device goes away while the app runs, the system SHALL keep the song and editing working and SHALL say that audio stopped and why.

#### Scenario: Output device available
- **GIVEN** a Windows machine with a working default output device
- **WHEN** the app starts
- **THEN** audio plays on that device and the buffer size, rate and latency are shown

#### Scenario: No output device
- **GIVEN** a Windows machine with no enabled output device
- **WHEN** the app starts
- **THEN** the app opens, editing works, and a message says audio is off because no speakers or headphones were found

#### Scenario: Device removed while playing
- **GIVEN** the song is playing through USB headphones on Windows
- **WHEN** the headphones are unplugged
- **THEN** the app keeps running with the song unchanged, and the audio status says audio stopped because the output device went away

### Requirement: Same sound on every platform
For the same project and sample rate, the system's rendering on Windows SHALL match its rendering on Linux within the render-equality tolerance.

#### Scenario: Export on both systems
- **GIVEN** a project using synth, drums, EQ, compression and automation
- **WHEN** it is exported at the same sample rate on Linux and on Windows
- **THEN** the two WAV files match sample by sample within the render-equality tolerance

### Requirement: Note response on Windows is recorded
The system's time from key press to sound on Windows SHALL be measured on a real Windows machine and recorded with the method and its limits. The 30 ms limit of "Immediate note response" SHALL NOT gate Windows.

#### Scenario: Windows latency is measured
- **GIVEN** the app running on a Windows machine with sound
- **WHEN** the key-press measurement runs over at least 200 presses
- **THEN** the median, 95th percentile and maximum are recorded together with the buffer size and latency in effect

## MODIFIED Requirements

### Requirement: Real-time safety
The system's audio callback code MUST NOT allocate memory, take locks or perform I/O, on every supported platform. Editing during playback SHALL reach the callback without blocking it. The system SHALL report audio dropouts to the user: on Linux, every dropout the audio server reports; on Windows, every dropout the system can detect from the output stream's timing and errors, which can be fewer than actually happened.

#### Scenario: Editing during playback
- **GIVEN** a song is playing
- **WHEN** the user adds notes, moves settings and saves
- **THEN** playback continues without dropouts caused by those actions

#### Scenario: Overload is visible
- **GIVEN** the song needs more processing than the machine can deliver in time
- **WHEN** a dropout occurs
- **THEN** a dropout count visible to the user increases

#### Scenario: Late output on Windows is counted
- **GIVEN** the song is playing on Windows
- **WHEN** the output stream plays a stretch of audio the app did not deliver in time
- **THEN** the dropout count increases
