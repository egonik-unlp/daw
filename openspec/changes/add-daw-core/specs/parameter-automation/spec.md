# Delta Spec: add-daw-core

**Capability:** parameter-automation
**Change:** add-daw-core

## Purpose

Letting any sound or mixing setting change over the course of a song.

## ADDED Requirements

### Requirement: Any setting can be automated
The system SHALL allow automation of every synth, drum and mixing setting, including macros, and SHALL NOT keep a list of settings that are excluded. Continuous settings SHALL change smoothly, and on/off or stepped settings SHALL change at the point written.

#### Scenario: Automating a deep setting
- **GIVEN** a synth with its filter settings open
- **WHEN** the user chooses to automate the filter resonance
- **THEN** a lane for that setting appears and can be edited

#### Scenario: Automating a stepped setting
- **GIVEN** a stepped setting such as an EQ bypass
- **WHEN** the user writes a change at bar 5
- **THEN** the setting changes at bar 5 exactly

### Requirement: Editing automation
The system SHALL let the user draw, move and delete automation points on a lane aligned with the song's bars and beats, and SHALL let the user remove a lane entirely.

#### Scenario: Drawing a rise
- **GIVEN** a lane for track level
- **WHEN** the user adds points that rise from bar 1 to bar 4
- **THEN** the level rises across those bars on playback

#### Scenario: Removing automation
- **GIVEN** a setting with an automation lane
- **WHEN** the user removes the lane
- **THEN** the setting returns to a fixed value and stops changing over time

### Requirement: Automated playback
The system SHALL apply automation during playback with sample-accurate timing and without audible clicks, and SHALL show the setting's control moving with it.

#### Scenario: Control follows
- **GIVEN** an automated macro and its control on screen
- **WHEN** the song plays through the automated region
- **THEN** the sound changes and the control moves along with it

#### Scenario: Starting mid-song
- **GIVEN** automation that raises a level between bars 1 and 8
- **WHEN** playback starts at bar 5
- **THEN** the level starts at the value written for bar 5

### Requirement: Automation is kept and exported
The system SHALL save automation with the project and SHALL include it in exports.

#### Scenario: Save and reopen
- **GIVEN** a song with automation on a synth setting and on an EQ setting
- **WHEN** the project is closed and reopened
- **THEN** both lanes are unchanged and sound the same on playback

#### Scenario: Export
- **GIVEN** a song with automation
- **WHEN** it is exported
- **THEN** the automated changes can be heard in the WAV at the same positions as in playback
