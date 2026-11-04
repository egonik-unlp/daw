// Every text the interface words itself, in Spanish: rioplatense, with vos, plain words first and
// the Spanish technical term beside them. Typed by the English catalog, so a missing or extra key
// fails `tsc --noEmit`.
import type { Catalog } from './en';
import { num } from './locale.svelte';

const plural = (n: number, one: string, many: string) => `${num(n)} ${n === 1 ? one : many}`;

export const es: Catalog = {
  // ---- Idioma ----
  language: 'Idioma',
  followSystem: (current: string) => `Como el sistema (${current})`,
  languageChanged: 'Interfaz en español',
  settings: 'Ajustes',
  settingsButton: 'Ajustes…',
  settingsTitle: 'Ajustes de toda la app, como su idioma',
  close: 'Cerrar',

  // ---- Compartido ----
  thisTrack: 'esta pista',
  noTrack: 'ninguna pista',
  off: 'Apagado',
  cancel: 'Cancelar',
  barBeat: (bar: number, beat: string) => `compás ${bar} tiempo ${beat}`,
  silent: 'en silencio',
  decibels: (db: string) => `${db} dB`,
  percent: (n: string) => `${n} %`,
  units: { cents: 'cents', oct: 'oct', 'dB/oct': 'dB/oct' },

  // ---- Pantalla de inicio ----
  startTitle: 'Escribí una canción',
  startIntro: 'Un proyecto es una carpeta que guarda todo en un mismo lugar. Se guarda solo mientras trabajás.',
  newProject: 'Proyecto nuevo…',
  openProject: 'Abrir proyecto…',
  recentProjects: 'Proyectos recientes',

  // ---- Espacio de trabajo ----
  dismiss: 'Cerrar',
  tabsLabel: 'En qué trabajar en esta pista',
  tabNotes: 'Notas',
  tabBeat: 'Ritmo',
  tabSound: 'Sonido',
  tabMix: 'Mezcla',
  tabAutomation: 'Automatización',
  closeProject: 'Cerrar proyecto',
  keyboardEntryOnDrums: 'La entrada por teclado escribe notas, así que funciona en pistas de instrumento.',
  written: (note: string) => `${note} escrita`,

  // ---- Barra de transporte ----
  transport: 'Transporte',
  playControls: 'Controles de reproducción',
  playTitle: 'Reproducir o parar (Espacio)',
  play: '▶ Reproducir',
  stop: '■ Parar',
  recordTitle: 'Reproducir y escribir lo que toques en el teclado (R)',
  record: '● Grabar',
  toStartTitle: 'Volver al principio (Inicio)',
  toStart: 'Volver al principio',
  position: 'Posición',
  barDotBeat: (bar: number, beat: number) => `Compás ${bar}.${beat}`,
  speed: 'Velocidad',
  speedLabel: 'Velocidad, en pulsos por minuto (BPM)',
  bpm: 'BPM',
  key: 'Tonalidad',
  keyRootLabel: 'Tonalidad: su nota base',
  keyModeLabel: 'Tonalidad: mayor o menor',
  rootNames: ['Do', 'Do♯/Re♭', 'Re', 'Re♯/Mi♭', 'Mi', 'Fa', 'Fa♯/Sol♭', 'Sol', 'Sol♯/La♭', 'La', 'La♯/Si♭', 'Si'],
  major: 'mayor',
  minor: 'menor',
  clickTitle: 'Un clic en cada tiempo mientras suena. Nunca queda en la exportación.',
  click: '♩ Clic',
  undoTitle: 'Deshacer (Ctrl+Z)',
  undo: 'Deshacer',
  redoTitle: 'Rehacer (Ctrl+Shift+Z)',
  redo: 'Rehacer',
  exportTitle: 'Guardar la canción como archivo WAV (Ctrl+E)',
  exportButton: 'Exportar…',
  audioTitle: 'Tamaño del búfer, frecuencia de muestreo y cuánto tarda el sonido en salir de la computadora',
  dropouts: (n: number) => plural(n, 'corte', 'cortes'),
  rateDiffers: (project: string, server: string) =>
    `Este proyecto está en ${project} Hz y el servidor de audio funciona a ${server} Hz. Suena bien, y la exportación usa ${project} Hz, así que los dos pueden diferir muy poquito.`,

  // ---- Entrada por teclado ----
  entryOn: 'La entrada por teclado está activada.',
  entryChromaticBefore: 'Las teclas de letras suenan como un piano:',
  entryChromaticAfter: 'desde Do. Las doce notas.',
  entryInKey: (key: string) => `tocan las siete notas de ${key}, desde su nota base.`,
  entryOctave: (octave: number) => `bajan y suben una octava (ahora ${octave})`,
  useKeyNotes: 'Usar solo notas de la tonalidad',
  useAllNotes: 'Usar las doce notas',
  leaveEntry: 'Salir (Esc)',

  // ---- Exportar ----
  exportHeading: 'Exportar la canción',
  exportIntro:
    'Guarda toda la canción como un archivo WAV estéreo, desde el principio hasta el final del último sonido. Podés seguir trabajando mientras se procesa. No incluye los clics ni las notas que estés escuchando de prueba.',
  chooseFile: 'Elegir un archivo…',
  rendering: 'Procesando la canción tal como estaba cuando empezó la exportación.',
  exportProgress: 'Avance de la exportación',
  keepWorking: 'Seguir trabajando',
  exportSaved: (path: string, seconds: string) => `Se guardó ${path}, de ${seconds} segundos.`,
  exportOver: (db: string) =>
    `El momento más fuerte llega a ${db} dB, por encima del máximo. El archivo conserva esas muestras tal cual, pero pueden distorsionar al convertirlas o reproducirlas. Bajar el volumen de una pista lo arregla.`,
  exportWithin: (db: string) => `El momento más fuerte llega a ${db} dB, dentro del máximo.`,
  done: 'Listo',

  // ---- Pistas ----
  tracks: 'Pistas',
  noTracks: 'Esta canción todavía no tiene pistas. Agregá una acá abajo para empezar a escribir.',
  trackAdded: (name: string) => `Se agregó ${name}`,
  trackMoved: (name: string, up: boolean) => `${name} se movió ${up ? 'arriba' : 'abajo'}`,
  trackDeleted: (name: string) => `Se borró ${name}. Deshacer la trae de vuelta.`,
  newNameFor: (name: string) => `Nombre nuevo para ${name}`,
  selectTrackTitle: 'Elegí esta pista. Hacé doble clic para cambiarle el nombre.',
  drumTrack: 'pista de batería',
  instrumentTrack: 'pista de instrumento',
  muteFlag: 'M',
  muteTrack: (name: string) => `Silenciar ${name}`,
  muteTitle: 'Mute: silenciar esta pista (M)',
  soloFlag: 'S',
  soloTrack: (name: string) => `Solo ${name}`,
  soloTitle: 'Solo: escuchar solo las pistas en solo (S)',
  levelOf: (name: string) => `Volumen de ${name}`,
  levelNow: (name: string) => `Volumen de ${name} ahora`,
  rename: 'Cambiar nombre',
  moveUp: (name: string) => `Mover ${name} arriba`,
  moveDown: (name: string) => `Mover ${name} abajo`,
  delete: 'Borrar',
  automate: 'Automatizar',
  automated: 'Automatizado',
  automateShort: 'Auto',
  mute: 'Mute',
  solo: 'Solo',
  muteOf: (name: string) => `el mute de ${name}`,
  soloOf: (name: string) => `el solo de ${name}`,
  addInstrument: '+ Instrumento',
  addDrums: '+ Batería',
  wholeSong: 'Toda la canción',
  songLevelNow: 'Volumen de toda la canción ahora',
  songWentOver: 'Pasó el máximo, y eso puede distorsionar. Bajá el volumen de una pista.',
  deleteHeading: (name: string) => `¿Borrar “${name}”?`,
  deleteHolds: (n: number) =>
    `Tiene ${plural(n, 'nota', 'notas')}. Podés traerla de vuelta con deshacer (Ctrl+Z).`,
  keepIt: 'Dejarla',
  deleteTrack: 'Borrar pista',

  // ---- Medidores ----
  wentOver: (level: string) => `${level}, pasó el máximo`,
  over: 'PASADO',

  // ---- Controles y automatización ----
  laneDecides: ' Lo decide su carril: abrí el carril para cambiarlo.',
  automatedOpen: (name: string) => `${name} está automatizado: abrir su carril`,
  automateThis: (name: string) => `Automatizar ${name}`,
  laneDecidesTitle: 'Lo decide un carril. Abrilo para cambiarlo.',
  automateTitle: 'Hacer que esto cambie a lo largo de la canción.',

  // ---- Panel de sonido ----
  soundOf: (name: string) => `Sonido de ${name}`,
  sound: 'Sonido',
  fromFile: (name: string) => `${name} (de un archivo)`,
  save: 'Guardar…',
  load: 'Cargar…',
  soundSaved: 'Sonido guardado',
  soundLoaded: (name: string) => `Se cargó ${name}`,
  macros: 'Macros',
  harmonics: 'Armónicos',
  harmonicsIntro: 'Los tonos más agudos dentro de cada nota, desde la nota misma hacia arriba. Le dan su carácter.',
  harmonicLevels: 'Niveles de los armónicos',
  loudnessOverTime: 'Volumen a lo largo de la nota',
  amplitudeEnvelope: 'Envolvente de amplitud',
  brightnessOverTime: 'Brillo a lo largo de la nota',
  filterEnvelope: 'Envolvente del filtro',
  envelopeShape: 'La forma que hacen estos ajustes durante una nota',
  oscillator: 'Oscilador',
  setWaveform: 'Poner los armónicos en una forma de onda básica',
  waveforms: { Saw: 'Sierra', Square: 'Cuadrada', Triangle: 'Triangular' },
  filter: 'Filtro',
  lfo: 'LFO',
  unison: 'Unísono',
  everythingElse: 'Todo lo demás',
  more: 'Más ▾',
  less: 'Menos ▴',
  moreSays: [
    'Armónicos, y cómo cambian el volumen y el brillo a lo largo de la nota',
    'Oscilador, filtro, ondulación y capas, por sus nombres habituales',
    'Todo lo demás',
  ],

  // ---- Sonidos de batería ----
  hear: '▶ Escuchar',
  hearThe: (sound: string) => `Escuchar ${sound.toLowerCase()}`,

  // ---- Panel de mezcla ----
  mixOf: (name: string) => `Mezcla de ${name}`,
  toneRegion: 'Tono (ecualizador)',
  tone: 'Tono',
  eq: 'Ecualizador',
  toneIntro: 'Sube o baja partes del sonido de esta pista.',
  eqKept: 'Salteado: tus ajustes se conservan',
  active: 'Activo',
  bypass: 'Bypass',
  bypassed: 'Salteado',
  eqBypassName: 'el bypass del ecualizador',
  compRegion: 'Emparejado (compresor)',
  eveningOut: 'Emparejado',
  compressor: 'Compresor',
  compIntro: 'Baja los momentos fuertes, así las notas fuertes y las suaves quedan más parejas.',
  compBypassName: 'el bypass del compresor',
  reductionLabel: 'Cuánto está bajando el compresor esta pista',
  turningDown: (db: string) => `Bajando ${db} dB`,
  notTurningDown: 'No está bajando nada',
  eqGroups: { lowCut: 'Sacar graves', lows: 'Graves', first: 'Primera banda', second: 'Segunda banda', highs: 'Agudos' },

  // ---- Imagen del ecualizador ----
  pointAtPicture: 'Señalá cualquier parte de la imagen para leer qué hace.',
  putBack: 'Hacé doble clic para volverlo a su lugar.',
  bandBelow: (band: string, hz: number) => `${band} por debajo de ${hz} hercios`,
  bandChange: (band: string, up: boolean, db: string, hz: number) =>
    `${band} ${up ? 'sube' : 'baja'} ${db} decibeles en ${hz} hercios`,
  eqSummary: (bypassed: boolean, changes: string[]) =>
    `${bypassed ? 'Salteado. ' : ''}Curva del ecualizador sobre el sonido de la pista. ${changes.length ? changes.join(', ') : 'Plana: no cambia nada.'}`,
  noSoundHere: 'Esta pista no suena ahora. Tocá Reproducir para verla acá.',
  whatEachPartDoes: 'Qué hace cada parte del sonido',
  regionRange: (term: string, from: number, to: number) => `(${term}, de ${from} a ${to} Hz)`,
  eqRegions: {
    rumble: { name: 'Retumbe', term: 'Subgraves', says: 'Se siente más de lo que se oye. Casi siempre se puede sacar, salvo en un bombo o un bajo.' },
    weight: { name: 'Peso', term: 'Graves', says: 'Lo que hace que el bajo y el bombo se sientan grandes. De más, suena retumbante.' },
    body: { name: 'Cuerpo', term: 'Medios graves', says: 'La calidez de la mayoría de los instrumentos. De más, suena embarrado o encajonado.' },
    character: { name: 'Carácter', term: 'Medios', says: 'Lo que hace reconocible a un instrumento. De más, suena nasal.' },
    presence: { name: 'Presencia', term: 'Medios agudos', says: 'Hace que un sonido se sienta cerca y claro. De más, suena áspero.' },
    air: { name: 'Aire', term: 'Agudos', says: 'Brillo y apertura. De más, suena a siseo.' },
  },
  eqBands: {
    lowCut: 'Arrastrá hacia los costados para sacar todo lo que esté más abajo.',
    lows: 'Arrastrá hacia arriba o abajo para cambiar todo lo que esté más abajo.',
    first: 'Arrastrá para subir o bajar una parte del sonido.',
    second: 'Arrastrá para subir o bajar otra parte del sonido.',
    highs: 'Arrastrá hacia arriba o abajo para cambiar todo lo que esté más arriba.',
  },

  // ---- Automatización ----
  scopes: { Synth: 'Sonido', Drum: 'Sonidos de batería', Mix: 'Mezcla' },
  automationOf: (name: string) => `Automatización de ${name}`,
  changesOverSong: 'Cambios a lo largo de la canción',
  automation: 'Automatización',
  automationIntro:
    'Hacé clic o arrastrá en un carril para dibujar un cambio. Arrastrá un punto para moverlo. Hacé clic derecho en un punto para borrarlo.',
  addLane: 'Agregar un carril',
  chooseSetting: 'Elegí un ajuste…',
  noLanes:
    'Todavía no hay nada en esta pista que cambie a lo largo de la canción. Elegí un ajuste arriba, o tocá Automatizar en cualquier control.',
  settingNow: (label: string) => `${label} ahora`,
  fixed: 'Fijo',
  removeLaneFor: (label: string) => `Sacar el carril de ${label}`,
  removeLane: 'Sacar carril',
  noRoomForPoint: 'Acá no entra otro punto.',
  pointDeleted: (place: string) => `Se borró el punto en ${place}`,
  laneHelp: (label: string) =>
    `Carril de ${label}. Izquierda y Derecha eligen un punto, Shift lo mueve a lo largo de la canción, Arriba y Abajo lo cambian, Enter agrega uno, Suprimir lo borra.`,

  // ---- Acordes ----
  chordAt: (place: string) => `Acorde en ${place}`,
  chordIntro:
    'Dura hasta el próximo acorde. Los acordes solo cambian las pistas de ayuda: no suenan ni escriben notas.',
  inKey: (key: string) => `En ${key}`,
  anyOtherChord: 'Cualquier otro',
  root: 'Nota base',
  chordType: 'Tipo',
  qualities: { Major: 'Mayor', Minor: 'Menor', Diminished: 'Disminuido' },
  placeChord: 'Poner',
  removeChord: 'Sacar este acorde',

  // ---- Vista de la canción ----
  overviewLabel: 'Toda la canción. Movete para saltar a otro lugar.',

  // ---- Piano roll ----
  pianoRoll: 'Piano roll',
  grid: 'Grilla',
  gridForNotes: 'Grilla a la que se ajustan las notas',
  hearNotesTitle: 'Escuchar cada nota al ponerla o elegirla',
  hearNotes: 'Escuchar notas',
  keyboardEntryTitle: 'Escribir notas desde el teclado (K)',
  keyboardEntry: 'Entrada por teclado',
  chordsTitle: 'Mostrar una fila de acordes arriba de las notas. Es opcional, y los acordes nunca escriben notas.',
  chords: 'Acordes',
  strength: 'Fuerza',
  rollHelp:
    'Hacé clic para agregar una nota, arrastrá su final para cambiarle la duración, arrastrala para moverla, clic derecho para borrarla. Con esta zona activa: las flechas mueven el cursor, Enter elige la nota que está ahí, arriba y abajo cambian su altura.',
  rollLabel: (track: string, notes: number) => `Piano roll de ${track}. ${plural(notes, 'nota', 'notas')}.`,
  aboutSelection: 'Sobre lo elegido',
  selectANote: 'Elegí una nota para ver qué es en esta tonalidad.',
  chordRowHelp: 'Hacé clic en la fila de acordes para poner un acorde, o tocá C. El clic derecho saca uno.',
  chordMarks: '◆ estable sobre este acorde · · tensa sobre él · rayada: fuera de la tonalidad, igual se puede',
  inKeyShort: 'en la tonalidad',
  outOfKey: 'fuera de la tonalidad',
  notesSelected: (n: number) => `${num(n)} notas elegidas`,
  noNoteAt: (place: string) => `No hay ninguna nota en ${place}`,
  noteAt: (note: string, place: string) => `${note} en ${place}`,

  // ---- Grilla de batería ----
  drumGrid: 'Grilla de batería',
  gridForHits: 'Grilla a la que se ajustan los golpes',
  hearHitsTitle: 'Escuchar cada golpe al agregarlo',
  hearHits: 'Escuchar golpes',
  gridHelp:
    'Hacé clic en una celda para agregar o sacar un golpe. El clic derecho también saca. Con esta zona activa: las flechas mueven, Enter agrega o saca, menos e igual cambian qué tan fuerte es el golpe.',
  gridLabel: (track: string, hits: number) => `Grilla de batería de ${track}. ${plural(hits, 'golpe', 'golpes')}.`,
  howHard: 'Qué tan fuerte:',
  hitAdded: (sound: string, place: string) => `${sound} agregado en ${place}`,
  hitRemoved: (sound: string, place: string) => `${sound} sacado en ${place}`,
  hasHit: ', tiene un golpe',
  hitStrength: (sound: string, percent: string) => `${sound}, fuerza ${percent}`,
};
