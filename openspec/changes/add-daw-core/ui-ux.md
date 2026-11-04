# UI/UX: add-daw-core

**Estado:** Aplica

**Justificación si "No aplica":** —

## Componentes y flujos

Single-window desktop app. There are no existing components in this repo. The navigation lessons from `tuned-record`'s first hands-on test carry over (`tuned-record/openspec/changes/add-pitch-follow-recorder/ui-ux.md`): a whole-song overview to jump around in, a clear statement of what Play will play, and an obvious mouse model.

| Componente | Cambio | Estados |
|---|---|---|
| Start screen | New: create project in an empty folder, open project, recent projects | empty, error (folder not empty, damaged project, newer format) |
| Transport bar | New: play/stop, record, return to start, position in bars and beats, tempo, key, metronome toggle, a line saying what Play will play, audio status (buffer, rate, latency, dropouts), export | stopped, playing, recording, audio off (message with what to install), rate mismatch (note), dropouts increasing |
| Song overview | New: the whole song as a strip with one lane per track, playhead and visible window; click or drag to jump | empty song (short default length), with content |
| Track list | New: add, name, reorder and delete tracks; level, mute, solo and meter per track; song meter | no tracks (prompt to add the first), solo active, song over full scale |
| Timeline | New: bars and beats ruler, optional chord row, each track's content in place | no content, playing, selection |
| Piano roll | New: rows by pitch, grid, notes, strength lane, key and chord hints | key only, key + chord, grid off, keyboard entry on (with cursor), previews off |
| Drum grid | New: one lane per sound, hits on a grid, strength lane | empty, playing |
| Sound panel (synth) | New: starting sound, four macros; "More" opens harmonics + loudness + brightness; "More" again opens standard controls; then all settings. Save and load sound | level 0–3, per track; sound loaded from a file |
| Sound panel (drums) | New: pitch, length and tone per drum sound | per sound |
| Mix panel | New: EQ curve over live spectrum, compressor with reduction display, bypass for each | bypassed, active, no signal (flat spectrum) |
| Automation lanes | New: "Automate" on any control opens its lane under the track; draw, move and delete points; remove lane | no lanes, lane open, automated control (marked, moves in playback) |
| Control | New shared element: name, value, plain-language description and standard term on hover or focus | normal, automated, macro-affected, focused |
| Note details | New: selected note in plain language ("the 5th of C major, stable over C") | nothing selected, one note, several notes |
| Export dialog | New: choose file, progress, peak report | idle, rendering, done (peak fine or over), error |

**Main flow:** create project → set key and tempo (or keep defaults) → add a track and pick a starting sound → write notes by mouse, or press `K` and write from the keyboard, hearing each one → add a drum track and click in a beat → add a second instrument → adjust macros, opening deeper levels only if wanted → adjust EQ, compression and automation → export.

**First run:** a new project opens with one instrument track, a starting sound and an empty piano roll in C major at 120 BPM, so the first click makes a sound. There's no required setup or tour.

**Language:** controls lead with plain language and show the standard term alongside it. Nothing assumes production vocabulary, and physics terms are not used.

**Keyboard shortcuts:** Space play/stop · R record · Home to start · ←/→ move cursor · Ctrl+Z / Ctrl+Shift+Z undo/redo · Delete delete selection (asks first only for whole tracks) · 1–4 switch detail panel · M mute track · S solo track · Ctrl+E export · `K` enter note-entry mode.

**Note-entry mode:** while on, letter keys play notes and don't trigger shortcuts, and a clear banner says so. `Esc` leaves it. Space, arrows and undo keep working.

| Mode | Keys |
|---|---|
| Key-locked (default) | `A S D F G H J` = the seven notes of the key from the root; `Z`/`X` octave down/up |
| Chromatic | `A W S E D F T G Y H U J` = piano layout from C; `Z`/`X` octave down/up |

The mode switch is on the banner, also on `Shift+K`.

**Hints:** a piano roll row is either in key or out of key, with chord tones marked when there's a chord. Out-of-key rows can always take notes: hints inform and never prevent.

## Wireframes / mockups

Sin mockup visual; ASCII layout:

```
┌──────────────────────────────────────────────────────────────────────────────────────┐
│ my-song  ▶ ■ ● ⏮  Bar 5.1  120 BPM  A minor  ♩click   Plays: all tracks   256·48k·9ms │
├──────────────────────────────────────────────────────────────────────────────────────┤
│ ▁▂▁▃▁▂▁▃▁▂  ▁▂▁▃▁▂▁▃▁▂        [▒▒▒▒ visible window ▒▒▒▒]        ▏ playhead  (overview) │
├────────────────────┬─────────────────────────────────────────────────────────────────┤
│ TRACKS       [+]   │ 1       2       3       4       5       6       7       8       │
│ ▌Melody  M S ─●─ ▮ │ chords:  F           G           Am          Am      [+ chords]  │
│ ▌Drums   M S ─●─ ▮ │ ┌───────────────────────────────────────────────────────────┐   │
│ ▌Pad     M S ─●─ ▮ │ │ C5 ·      ██                                                 │   │
│                    │ │ B4 ·  ·  ·  ·  ·  ·  ·                      in key: bright   │   │
│                    │ │ A4 ◆ ████     ██                  ◆ chord tone = stable      │   │
│ Song  ──●── ▮▮     │ │ G♯4░░░░░░░░░░░░░░░░░░░░░░░░░░░░░   ░ out of key, still allowed │   │
│                    │ │ G4 ·        █████                                            │   │
│                    │ │ strength ▂▅▂▂▇▂▂▅                                           │   │
│                    │ └───────────────────────────────────────────────────────────┘   │
├────────────────────┴─────────────────────────────────────────────────────────────────┤
│ [Notes] [Sound] [Mix] [Automation]     A4: the 1st of A minor, stable over F's 3rd   │
├──────────────────────────────────────────────────────────────────────────────────────┤
│ Sound: Warm pluck ▾   Save  Load                                                     │
│  Bright ◯   Body ◯   Punch ◯   Motion ◯                         [More ▾]             │
│  How clear or dull it sounds. Each control has an "Automate" action.                 │
└──────────────────────────────────────────────────────────────────────────────────────┘

Sound panel, opened one level ("More"):        Mix panel:
  Harmonics        Loudness      Brightness      EQ ▁▂▅▆▅▃▂▁ with curve   [bypass]
  █ ▆ ▅ ▃ ▂ ▂ ▁ ▁    ╱╲___        ╱╲__           Compressor ──●──  ▮▮▯▯ reducing 3 dB
  [More ▾] → Oscillator · Filter · Envelope · LFO
```

## Accesibilidad

The result of the UI technology test changes how this is delivered. These decisions hold in either case; the roles below apply to Tauri, and under egui they go through its AccessKit support, which needs checking for each custom-drawn part.

| Aspecto | Decisión |
|---|---|
| Roles ARIA | Native buttons and sliders for controls, with `aria-valuetext` in real units ("−3 dB", "A4"). Panels are labelled regions. Tracks are a list. The canvas timeline and piano roll have a text alternative: an `aria-live` region announces position and the note under the cursor ("A4, bar 3 beat 1, in key") |
| Navegación por teclado | Every action is reachable without a mouse: Tab through regions and controls, arrows adjust sliders, and note entry and the cursor work from the keyboard. Automation points can be added and moved by keyboard. Note-entry mode doesn't trap focus: `Esc` always leaves it |
| Foco visible | A visible focus ring on all controls, and a distinct cursor in the piano roll and drum grid |
| Contraste | WCAG AA (4.5:1 text, 3:1 graphics) in light and dark themes. Hints don't rely on colour alone: chord tones have a marker, and out-of-key rows have a pattern. Meters show clipping with a label, not only red |
| Lectores de pantalla | Descriptions and standard terms are in accessible names and descriptions. Status changes (audio off, dropouts, export done) use a polite live region |
| Movimiento | Honours reduced motion for non-essential animation. The playhead and meters still move, since they are the information |
