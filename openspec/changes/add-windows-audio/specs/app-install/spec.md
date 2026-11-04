# Delta Spec: add-windows-audio

**Capability:** app-install
**Change:** add-windows-audio

## Purpose

Getting the app onto a machine: what each platform's build produces and what installing it needs.

## ADDED Requirements

### Requirement: Windows installer
The system's release build on Windows SHALL produce an installer that installs the app for the current user, adds it to the Start menu and can be removed from the system's app list. The installed app SHALL run without development tools on the machine.

#### Scenario: Install and run
- **GIVEN** a Windows 10 or 11 machine without Rust, Node or build tools
- **WHEN** the user runs the installer and opens the app from the Start menu
- **THEN** the app opens and plays sound

#### Scenario: Uninstall
- **GIVEN** the app installed with the installer
- **WHEN** the user removes it from the system's app list
- **THEN** the app's program files are gone, and the user's projects are untouched
