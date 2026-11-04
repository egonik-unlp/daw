# Delta Spec: add-windows-audio

**Capability:** song-project
**Change:** add-windows-audio

## MODIFIED Requirements

### Requirement: Continuous saving
The system SHALL save changes without an explicit save action, on Linux and on Windows, and SHALL write the project so that an interrupted save cannot damage the last good version. If another program briefly holds the project file, the system SHALL retry the save, and SHALL tell the user only if saving keeps failing.

#### Scenario: Unexpected exit
- **GIVEN** the user has been editing a song
- **WHEN** the app exits unexpectedly
- **THEN** on reopening, the song contains the edits from up to shortly before the exit

#### Scenario: Saving on Windows
- **GIVEN** a project open on Windows
- **WHEN** the user edits the song
- **THEN** the change is saved without any error shown, and reopening the project shows it

#### Scenario: File briefly held by another program
- **GIVEN** a program such as a virus scanner has the project file open for a moment
- **WHEN** the app saves
- **THEN** the save succeeds once the file is released, and no error is shown
