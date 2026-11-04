// Runs in a special build of the real app, through `api.ts` and the real Rust commands, to catch what
// a mock can't: a command or argument that doesn't line up, and anything WebKitGTK does differently.
// `crates/daw-app/selftest.sh` runs it. Previews stay off and nothing plays with notes, so it's silent.
import { invoke } from '@tauri-apps/api/core';

import { api, type AppState, type SongView } from './api';
import { store, TICKS_PER_BAR, TICKS_PER_BEAT } from './store.svelte';

const lines: string[] = [];
let failed = false;

function check(ok: boolean, what: string) {
  lines.push(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
  if (!ok) failed = true;
}

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function key(type: 'keydown' | 'keyup', code: string, extra: KeyboardEventInit = {}) {
  window.dispatchEvent(new KeyboardEvent(type, { code, bubbles: true, cancelable: true, ...extra }));
}

async function press(code: string) {
  key('keydown', code);
  await wait(30);
  key('keyup', code);
  await wait(30);
}

/** What the store shows for the current track, the way the interface reads it. */
const shownNotes = () => store.currentTrack()?.notes ?? [];

// Where the drum grid's cells are, from drumGeometry.ts.
const GRID_GUTTER = 104;
const STRENGTH_ROW = 64;

async function run(folder: string) {
  let refused = '';
  // The checks below read English text, whatever the machine's language.
  store.applyTexts(await api.setLanguage('en'));
  await wait(50);

  // Projects.
  const empty: AppState = await api.currentState();
  check(empty.project === null, 'the app starts with no project');
  check(document.body.textContent?.includes('Write a song') ?? false, 'the start screen shows');
  check(Array.isArray(await api.recentProjects()), 'recent projects can be read');

  const projectDir = `${folder}/song`;
  await invoke('selftest_mkdir', { path: projectDir });
  const created = await api.createProject(projectDir);
  check(created.project === 'song', 'a project can be created');
  check(created.song.changedTracks.length === 1, 'it has one track');
  check(created.song.key.name === 'C major' && created.song.bpm === 120, 'in C major at 120');
  check(created.transport.audio.offMessage === null, `audio is on: ${created.transport.audio.offMessage ?? ''}`);
  check(created.transport.audio.buffer > 0, `the buffer is reported: ${created.transport.audio.buffer}`);
  check(created.transport.audio.latencyMs > 0, `latency is reported: ${created.transport.audio.latencyMs}`);
  const track = created.song.changedTracks[0].id;

  // Silence for the rest of the test.
  check((await api.setPreviews(false)).previews === false, 'hearing notes can be turned off');

  // Transport, with nothing to hear yet.
  check((await api.setMetronome(false)).metronome === false, 'the click can be set');
  check((await api.play()).playing, 'play starts');
  await wait(300);
  const playing = await api.transport();
  check(playing.playing && playing.tick > 0, `the position advances: ${playing.tick}`);
  const [stopped] = await api.stop();
  check(!stopped.playing, 'stop stops');
  check((await api.seek(TICKS_PER_BAR * 2)).bar === 3, 'seek moves to bar 3');
  check((await api.seek(0)).bar === 1, 'and back');

  // Edits.
  const [noteId, afterAdd] = await api.addNote(track, { pitch: 60, start: 0, len: TICKS_PER_BEAT });
  check(afterAdd.changedTracks[0]?.notes.length === 1, 'a note can be added');
  check(afterAdd.changedTracks[0].notes[0].strength > 0, 'with the default strength');
  let view: SongView = await api.changeNote(track, noteId, { pitch: 62, len: 480, strength: 0.5 });
  const changed = view.changedTracks[0].notes[0];
  check(changed.pitch === 62 && changed.len === 480 && changed.strength === 0.5, 'a note can be changed');
  view = await api.undo();
  check(view.changedTracks[0].notes[0].pitch === 60, 'undo restores it');
  view = await api.redo();
  check(view.changedTracks[0].notes[0].pitch === 62, 'redo reapplies it');
  await api.beginGesture();
  await api.changeNote(track, noteId, { pitch: 64 });
  await api.changeNote(track, noteId, { pitch: 65 });
  await api.endGesture();
  view = await api.undo();
  check(view.changedTracks[0].notes[0].pitch === 62, 'a drag undoes in one step');
  view = await api.deleteNotes(track, [noteId]);
  check(view.changedTracks[0].notes.length === 0, 'notes can be deleted');
  view = await api.setTempo(90);
  check(view.bpm === 90, 'the speed can be set');
  view = await api.setKey(9, true);
  check(view.key.name === 'A minor' && view.key.inKey[9] && !view.key.inKey[8], 'the key can be set, and hints follow');
  check((await api.describePitch(68)) === 'G♯4: not in A minor', 'notes are described');

  // The real interface picks this up as it would on opening a project.
  store.project = created.project;
  store.applySong(await api.undo());
  store.applySong(await api.undo());
  store.entry = await api.setGrid(TICKS_PER_BEAT / 2, true);
  store.entry = await api.setCursor(0);
  store.transport = await api.transport();
  await wait(100);
  check(document.querySelector('.surface canvas') !== null, 'the piano roll is showing');

  // Keyboard entry, from real key events through the real handlers.
  key('keydown', 'KeyK');
  await wait(50);
  check(store.noteEntry, 'K turns keyboard entry on');
  check(document.body.textContent?.includes('Keyboard entry is on') ?? false, 'and says so');
  for (const code of ['KeyA', 'KeyS', 'KeyD']) await press(code);
  const written = shownNotes().map((n) => [n.pitch, n.start, n.len].join(':'));
  check(written.join(' ') === '60:0:480 62:480:480 64:960:480', `three keys write three notes: ${written.join(' ')}`);
  check(store.entry?.cursor === 1440, `the cursor moved on: ${store.entry?.cursor}`);

  // A repeat reported as a fresh press, as WebKitGTK can, writes nothing more.
  key('keydown', 'KeyF');
  await wait(30);
  key('keydown', 'KeyF');
  await wait(30);
  key('keyup', 'KeyF');
  await wait(30);
  check(shownNotes().length === 4, `a repeating key writes one note: ${shownNotes().length}`);

  await press('KeyX');
  check(store.entry?.octave === 5, 'X moves up an octave');
  await press('KeyZ');
  key('keydown', 'KeyK', { shiftKey: true });
  await wait(50);
  check(store.entry?.mode === 'chromatic', 'Shift+K switches to all twelve notes');
  await press('KeyW');
  const sharp = shownNotes()[shownNotes().length - 1];
  check(sharp.pitch === 61, `W is C♯: ${sharp.pitch}`);
  key('keydown', 'KeyK', { shiftKey: true });
  await wait(50);
  key('keydown', 'Escape');
  await wait(50);
  check(!store.noteEntry, 'Esc leaves keyboard entry');

  key('keydown', 'KeyZ', { ctrlKey: true });
  await wait(50);
  check(shownNotes().length === 4, 'Ctrl+Z undoes the last note');

  // Export, while the song is playing: silence requires no notes, so it plays from far past them.
  store.transport = await api.seek(TICKS_PER_BAR * 500);
  store.transport = await api.play();
  const exportPath = `${folder}/out.wav`;
  await api.startExport(exportPath);
  let status = await api.exportStatus();
  const polled = performance.now();
  while (status?.state === 'rendering' && performance.now() - polled < 30_000) {
    await wait(20);
    status = await api.exportStatus();
  }
  check(status?.state === 'done', `the export finishes: ${JSON.stringify(status)}`);
  if (status?.state === 'done') {
    check(status.report.peak > 0, `and reports a peak: ${status.report.peakDb.toFixed(1)} dB`);
    check(status.report.seconds > 0, `and a length: ${status.report.seconds.toFixed(2)} s`);
  }
  const [afterExport] = await api.stop();
  check(afterExport.audio.dropouts === 0, `no dropouts so far: ${afterExport.audio.dropouts}`);
  await api.clearExport();
  check((await api.exportStatus()) === null, 'a finished export can be cleared');

  // Chords: the spec's example, A minor with F on bar 1.
  await api.setKey(9, true);
  const withChord = await api.setChord(0, 5, 'Major');
  check(withChord.chords[0]?.name === 'F', `a chord can be placed: ${withChord.chords[0]?.name}`);
  const stable = withChord.chords[0].tones.flatMap((on, pc) => (on ? [pc] : []));
  check(stable.join() === '0,5,9', `F, A and C are stable over it: ${stable}`);
  check(withChord.key.chords.map((c) => c.name).join(' ') === 'Am B° C Dm Em F G', 'the key offers its seven chords');
  const told = await api.describePitch(69, 0);
  check(told.includes('stable over F'), `a note is described against it: ${told}`);
  store.applySong(withChord);
  await wait(100);
  check((await api.removeChord(0)).chords.length === 0, 'a chord can be removed');
  store.applySong(await api.undo());
  store.applySong(await api.undo());
  store.applySong(await api.undo());

  // Tracks.
  const defs = await api.paramDefs();
  check(defs.some((d) => d.id === 'mix/solo') && defs.some((d) => d.id === 'drum/kick.length'), 'settings can be read');
  const sounds = await api.drumSounds();
  check(sounds.map((d) => d.pitch).join() === '46,42,38,36', `drum sounds can be read: ${sounds.map((d) => d.name)}`);
  check(sounds.every((d) => d.params.every((i) => defs[i].id.startsWith('drum/'))), 'and they point at their settings');
  const [drumId, withDrums] = await api.addTrack('Drums');
  store.applySong(withDrums);
  check(withDrums.trackOrder.length === 2, 'a drum track can be added');
  check(withDrums.changedTracks.length === 1 && withDrums.changedTracks[0].kind === 'Drums', 'only it comes back as changed');
  store.applySong(await api.renameTrack(drumId, 'Beat'));
  check(store.tracks.get(drumId)?.name === 'Beat', 'it can be renamed');
  store.applySong(await api.moveTrack(drumId, 0));
  check(store.song?.trackOrder[0] === drumId, 'it can be moved');
  await wait(50);
  check(document.querySelector('.tracks')?.textContent?.includes('Beat') ?? false, 'the list shows it');

  // Settings, through the same path a control uses.
  store.applySong(await api.setParam(drumId, 'mix/mute', 1));
  check(store.param(store.tracks.get(drumId)!, 'mix/mute') === 1, 'mute is kept');
  check((await api.transport()).plays.includes('except Beat'), 'and Play says who it leaves out');
  store.applySong(await api.setParam(drumId, 'mix/mute', 0));
  store.applySong(await api.setParam(track, 'mix/level', -6));
  check(store.param(store.tracks.get(track)!, 'mix/level') === -6, 'a level is kept');
  await api.setParam(drumId, 'no/such.setting', 1).catch((e) => (refused = String(e)));
  check(refused.includes('no setting'), 'an unknown setting is refused');

  // The mix panel's settings and what it reads, on the real path.
  store.applySong(await api.setParam(track, 'mix/eq.low_cut', 300));
  const curve = await api.eqCurve(track);
  check(curve.length > 100 && curve[0] < -20, `the EQ curve shows the cut: ${curve[0]}`);
  store.applySong(await api.setParam(track, 'mix/eq.bypass', 1));
  check((await api.eqCurve(track))[0] === curve[0], 'and a bypass keeps it');
  store.applySong(await api.setParam(track, 'mix/eq.bypass', 0));
  store.applySong(await api.setParam(track, 'mix/eq.low_cut', 20));
  store.panel = 'mix';
  await wait(200);
  const mixCanvas = document.querySelector('.surface canvas');
  check(mixCanvas !== null && mixCanvas.getBoundingClientRect().height > 100, 'the Mix tab shows the curve in this browser');
  const spectrumNow = (await api.mixView()).spectrum;
  check(spectrumNow.length === 0 || spectrumNow.length === 96, `the spectrum has its bands: ${spectrumNow.length}`);
  store.panel = 'notes';
  await wait(50);
  await api.watchTrack(track);
  await api.watchTrack(null);

  // Sounds and macros, on the real path.
  const sounds_ = await api.startingSounds();
  check(sounds_.length >= 4 && sounds_.every((s) => s.description.length > 0), `starting sounds can be read: ${sounds_.map((s) => s.name)}`);
  store.applySong(await api.chooseSound(track, sounds_[1].id));
  check(store.tracks.get(track)?.sound === sounds_[1].id, 'a starting sound can be chosen');
  const harmonicBefore = store.param(store.tracks.get(track)!, 'synth/harmonic.03');
  store.applySong(await api.setParam(track, 'synth/macro.body', 0.5));
  const harmonicUp = store.param(store.tracks.get(track)!, 'synth/harmonic.03');
  check(harmonicUp > harmonicBefore, `a macro moves the settings it pushes: ${harmonicBefore} to ${harmonicUp}`);
  store.applySong(await api.setParam(track, 'synth/macro.body', 0));
  check(store.param(store.tracks.get(track)!, 'synth/harmonic.03') === harmonicBefore, 'and coming back restores them');
  store.panel = 'sound';
  await wait(100);
  check(document.querySelectorAll('.macros input[type=range]').length === 4, 'the Sound tab opens on four macros');
  check(document.querySelector('.bars') === null, 'and nothing deeper');
  const soundPath = `${folder}/test-sound.json`;
  store.applySong(await api.saveSound(track, soundPath));
  store.applySong(await api.loadSound(track, soundPath));
  check(store.tracks.get(track)?.sound === 'test-sound', 'a sound can be saved and loaded');
  store.panel = 'notes';
  await wait(50);

  // Automation, on the real path.
  store.applySong(await api.addLane(track, 'mix/level'));
  let lane = store.tracks.get(track)?.automation[0];
  check(lane?.setting === 'mix/level' && lane.points.length === 1, 'a control can open a lane');
  store.applySong(await api.addLanePoint(track, 'mix/level', TICKS_PER_BEAT * 8, -30));
  const [landed, moved] = await api.moveLanePoint(track, 'mix/level', TICKS_PER_BEAT * 8, TICKS_PER_BEAT * 4, -24);
  store.applySong(moved);
  check(landed === TICKS_PER_BEAT * 4, 'a point can be moved');
  store.transport = await api.seek(TICKS_PER_BEAT * 4);
  const [, , automated] = await api.poll();
  store.applyAutomated(automated);
  const levelNow = store.param(store.tracks.get(track)!, 'mix/level');
  check(Math.abs(levelNow + 24) < 0.1, `a control reads its lane at the current position: ${levelNow}`);
  let lanedRefused = '';
  await api.setParam(track, 'mix/level', 0).catch((e) => (lanedRefused = String(e)));
  check(lanedRefused.includes('automated'), 'a setting with a lane says so');
  store.panel = 'automation';
  await wait(150);
  const laneCanvas = document.querySelector('.lanes canvas') as HTMLCanvasElement | null;
  check(laneCanvas !== null, 'the Automation tab shows a lane in this browser');
  if (laneCanvas) {
    // A real click on the real lane, in the app's real browser.
    laneCanvas.setPointerCapture = () => {};
    const box = laneCanvas.getBoundingClientRect();
    const at = { clientX: box.left + box.width * 0.75, clientY: box.top + box.height / 2, bubbles: true, button: 0, pointerId: 1 };
    laneCanvas.dispatchEvent(new PointerEvent('pointerdown', at));
    laneCanvas.dispatchEvent(new PointerEvent('pointerup', at));
    await wait(150);
    const drawn = store.tracks.get(track)?.automation[0].points.length;
    check(drawn === 3, `a click on a lane adds a point: ${drawn}`);
  }
  store.panel = 'notes';
  await wait(50);
  store.applySong(await api.deleteLanePoint(track, 'mix/level', TICKS_PER_BEAT * 4));
  store.applySong(await api.removeLane(track, 'mix/level'));
  check(store.tracks.get(track)?.automation.length === 0, 'and a lane can be removed');
  store.transport = await api.seek(0);
  await api.poll().then(([, , a]) => store.applyAutomated(a));

  // Drums, from a real click on the real grid.
  store.selectedTrack = drumId;
  store.entry = await api.setGrid(TICKS_PER_BEAT / 4, true);
  await wait(100);
  const canvas = document.querySelector('.grid canvas') as HTMLCanvasElement | null;
  check(canvas !== null, 'a drum track shows the drum grid');
  if (canvas) {
    const box = canvas.getBoundingClientRect();
    const click = (x: number, y: number) => {
      for (const type of ['pointerdown', 'pointerup']) {
        const at = { clientX: box.left + x, clientY: box.top + y, bubbles: true, button: 0, pointerId: 1 };
        canvas.dispatchEvent(new PointerEvent(type, at));
      }
    };
    // Bottom lane, a little inside the first cell. Pointer capture isn't available to synthetic
    // events, so it's stubbed for the click.
    canvas.setPointerCapture = () => {};
    const kickY = box.height - STRENGTH_ROW - 8;
    click(GRID_GUTTER + 3, kickY);
    await wait(100);
    const hits = store.tracks.get(drumId)?.notes ?? [];
    check(hits.length === 1 && hits[0].pitch === 36 && hits[0].start === 0, `a click adds a kick: ${JSON.stringify(hits)}`);
    click(GRID_GUTTER + 3, kickY);
    await wait(100);
    check(store.tracks.get(drumId)?.notes.length === 0, 'and a second click removes it');
  }
  key('keydown', 'KeyK');
  await wait(50);
  check(!store.noteEntry, 'K does not write scale notes onto a drum track');
  key('keydown', 'KeyM');
  await wait(50);
  check(store.param(store.tracks.get(drumId)!, 'mix/mute') === 1, 'M mutes the track');
  key('keydown', 'KeyM');
  await wait(50);
  key('keydown', 'KeyS');
  await wait(50);
  check(store.param(store.tracks.get(drumId)!, 'mix/solo') === 1, 'S solos the track');
  key('keydown', 'KeyS');
  await wait(50);
  const [, polledMeters] = await api.poll();
  check(polledMeters.tracks.length === 2, `meters report each track: ${polledMeters.tracks.length}`);
  store.selectedTrack = track;

  // A hit written and saved, so reopening has to bring drums back too.
  store.applySong((await api.addNote(drumId, { pitch: 38, start: 0, len: 240 }))[1]);
  let notDrum = '';
  await api.addNote(drumId, { pitch: 60, start: 0, len: 240 }).catch((e) => (notDrum = String(e)));
  check(notDrum.includes('no sound'), 'a drum track refuses a note it has no sound for');

  // Language: every text switches, and the song, the selection and undo stay as they were.
  store.selectedTrack = track;
  store.panel = 'sound';
  const first = store.currentTrack()?.notes[0];
  if (first) store.selectedNotes = new Set([first.id]);
  const notesBefore = JSON.stringify(store.currentTrack()?.notes);
  const couldUndo = store.song?.canUndo;
  store.applyTexts(await api.setLanguage('es'));
  await wait(150);
  check(store.language.language === 'es' && document.documentElement.lang === 'es', 'the language can be set to Spanish');
  check(store.song?.key.pitchNames[60] === 'Do4', `notes are named in Spanish: ${store.song?.key.pitchNames[60]}`);
  const attack = store.paramDefs.find((d) => d.id === 'synth/amp.attack');
  check(attack?.term === 'Ataque', `settings are worded in Spanish: ${attack?.label} (${attack?.term})`);
  const macros = document.querySelector('.macros')?.textContent ?? '';
  check(macros.includes('Brillo'), `and the controls show it: ${macros.slice(0, 40)}`);
  check(document.querySelector('.tracks h2')?.textContent === 'Pistas', 'and so does the interface');
  check(JSON.stringify(store.currentTrack()?.notes) === notesBefore, 'the song survives the switch');
  check(first === undefined || store.selectedNotes.has(first.id), 'and so does the selection');
  check(store.song?.canUndo === couldUndo, 'and undo');
  const followed = await api.setLanguage(null);
  check(followed.language.choice === null && followed.language.language === followed.language.system, 'following the system again works');
  store.applyTexts(await api.setLanguage('en'));
  store.panel = 'notes';
  await wait(50);
  check(document.querySelector('.tracks h2')?.textContent === 'Tracks', 'and English comes back');

  // Saving and reopening.
  const before = await api.currentState();
  await api.closeProject();
  const reopened = await api.openProject(projectDir);
  const notes = (state: AppState) => JSON.stringify(state.song.changedTracks);
  check(notes(reopened) === notes(before), 'the project reopens exactly');
  check(reopened.song.bpm === before.song.bpm && reopened.song.key.name === before.song.key.name, 'with its speed and key');

  await api.openProject(folder).catch((e) => (refused = String(e)));
  check(refused.includes("doesn't hold a project"), `a folder with no project is refused: ${refused}`);
}

export async function runSelftest() {
  const folder = await invoke<string>('selftest_folder');
  try {
    await run(folder);
  } catch (e) {
    check(false, `stopped early: ${e}`);
  }
  await invoke('selftest_finish', { report: lines.join('\n'), failed });
}
