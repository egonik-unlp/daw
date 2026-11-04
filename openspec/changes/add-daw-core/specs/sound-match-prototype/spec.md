# Delta Spec: add-daw-core

**Capability:** sound-match-prototype
**Change:** add-daw-core

## Purpose

Finding out, before building anything into the app, whether searching the synth's settings gives a sound starting point worth keeping.

## ADDED Requirements

### Requirement: Matching outside the app
The system SHALL provide a tool, separate from the app, that takes an audio file and a time range and searches the synth's settings for a sound that approximates that passage.

#### Scenario: Matching a passage of a stem
- **GIVEN** a stem file and a time range containing a sound
- **WHEN** the tool runs
- **THEN** it finishes with a set of synth settings and no change to the input file

### Requirement: Real synth settings
The tool MUST search the same settings and use the same rendering as the app's synth, so that its results can be edited there with the usual controls.

#### Scenario: Result opens in the app
- **GIVEN** a result from the tool
- **WHEN** the user loads it onto a track in the app
- **THEN** the track plays that sound and its macros and deeper levels can be edited

### Requirement: Results for listening
The tool SHALL write, for each run, the settings as a sound file, an audio render of the result, the passage it was matched against, and a spectrum comparison of the two.

#### Scenario: Comparing by ear
- **GIVEN** a finished run
- **WHEN** the user opens its output folder
- **THEN** the target passage and the result can be played one after the other, and their spectra compared

### Requirement: Repeatable runs
The tool SHALL record the seed and inputs of each run, and the same seed and inputs SHALL produce the same result.

#### Scenario: Re-running
- **GIVEN** a recorded run
- **WHEN** it is run again with the recorded seed
- **THEN** the resulting settings are identical

### Requirement: Keep-or-rethink verdict
The prototype SHALL be judged by the user's ear, on a sound from the bass stem and on a sound from the "other" stem between 2:24 and 3:04 of Bizarre Love Triangle '94, and the verdict for each SHALL be recorded in the change's design. An approximate result counts as success if the user would keep working from it.

#### Scenario: Recording the verdict
- **GIVEN** results for both sounds
- **WHEN** the user has listened to them against their targets
- **THEN** design.md records keep or rethink for each, with the user's reasons

#### Scenario: A failed match still finishes the prototype
- **GIVEN** the user judges a result not worth keeping
- **WHEN** the verdict is recorded as rethink
- **THEN** the acceptance criterion is met, because the outcome is the decision and not a good match
