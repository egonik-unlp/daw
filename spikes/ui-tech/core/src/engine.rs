//! JACK over PipeWire, adapted from `tuned-record` at 9b44459 (`src/audio/engine/jack.rs`): voices
//! render in the callback, notes arrive through a lock-free ring, and each note's first rendered
//! period is timestamped for the analyzer.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicUsize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jack::{AudioOut, Client, ClientOptions, Control, LatencyType, Port, PortFlags, ProcessScope};

use crate::analysis::Rendered;
use crate::keyboard::{self, Press};
use crate::song::{Event, Song};
use crate::voice::Voice;
use crate::{Config, Mode, Transport, monotonic_ns};

pub const CLIENT_NAME: &str = "daw-ui-tech-test";
const REQUESTED_BUFFER: u32 = 256;
const SONG_VOICES: usize = 64;
const PREVIEW_VOICES: usize = 8;
const PREVIEW_TAG_BASE: u32 = 0x10000;
const SCRATCH_FRAMES: usize = 8192;
const RING: usize = 1024;

enum Command {
    NoteOn { midi: u8, t_rust_ns: i64 },
    NoteOff { midi: u8 },
    Play,
}

#[derive(Default)]
pub struct Shared {
    pub pos: AtomicU64,
    pub xruns: AtomicU32,
    pub buffer: AtomicU32,
    pub latency_frames: AtomicU32,
    pub rendered: AtomicUsize,
    /// Loudest output sample so far, in millionths of full scale: proof that sound was produced.
    pub peak_micro: AtomicU32,
    pub callback_max_ns: AtomicI64,
    pub callback_total_ns: AtomicI64,
    pub callbacks: AtomicU64,
    pub server_gone: AtomicBool,
}

struct Processor {
    out_l: Port<AudioOut>,
    out_r: Port<AudioOut>,
    shared: Arc<Shared>,
    commands: rtrb::Consumer<Command>,
    log: rtrb::Producer<Rendered>,
    song: Arc<Song>,
    voices: Box<[Voice]>,
    scratch: Box<[f32]>,
    next_event: usize,
    pos: u64,
    playing: bool,
    age: u64,
    rate: f32,
    gain: f32,
}

/// Oldest released voice first, then the oldest. An idle voice is used before either.
fn pick(voices: &[Voice]) -> usize {
    let mut best = 0;
    let mut best_score = (2u8, u64::MAX);
    for (i, v) in voices.iter().enumerate() {
        let score = match (v.active, v.released) {
            (false, _) => (0, 0),
            (true, true) => (1, v.age),
            (true, false) => (2, v.age),
        };
        if score < best_score {
            best_score = score;
            best = i;
        }
    }
    best
}

impl Processor {
    fn start_preview(&mut self, midi: u8) {
        let pool = &mut self.voices[SONG_VOICES..];
        let i = pick(pool);
        self.age += 1;
        pool[i].start(midi, PREVIEW_TAG_BASE | midi as u32, self.age, self.rate);
    }

    fn handle_commands(&mut self, t_callback_ns: i64, latency_frames: u32, buffer: u32) {
        while let Ok(cmd) = self.commands.pop() {
            match cmd {
                Command::NoteOn { midi, t_rust_ns } => {
                    self.start_preview(midi);
                    // A full log ring loses a sample, which the analyzer reports as a missed note.
                    let _ = self.log.push(Rendered {
                        midi,
                        t_rust_ns,
                        t_callback_ns,
                        latency_frames,
                        buffer,
                    });
                    self.shared.rendered.fetch_add(1, Relaxed);
                }
                Command::NoteOff { midi } => {
                    let tag = PREVIEW_TAG_BASE | midi as u32;
                    for v in self.voices[SONG_VOICES..].iter_mut() {
                        if v.active && v.tag == tag {
                            v.release();
                        }
                    }
                }
                Command::Play => self.playing = true,
            }
        }
    }

    fn apply_event(&mut self, e: Event) {
        let pool = &mut self.voices[..SONG_VOICES];
        if e.on {
            let i = pick(pool);
            self.age += 1;
            pool[i].start(e.midi, e.tag, self.age, self.rate);
        } else {
            for v in pool.iter_mut() {
                if v.active && !v.released && v.tag == e.tag {
                    v.release();
                }
            }
        }
    }

    /// Mixes `len` frames into the scratch buffer, splitting at song events.
    fn render(&mut self, len: usize) {
        self.scratch[..len].fill(0.0);
        let mut done = 0;
        while done < len {
            let mut end = len;
            if self.playing {
                while let Some(e) = self.song.events.get(self.next_event).copied() {
                    if e.frame > self.pos {
                        end = end.min(done + (e.frame - self.pos) as usize);
                        break;
                    }
                    self.apply_event(e);
                    self.next_event += 1;
                }
                let to_end = self.song.length_frames.saturating_sub(self.pos) as usize;
                end = end.min(done + to_end.max(1));
            }
            for v in self.voices.iter_mut() {
                v.render_add(&mut self.scratch[done..end]);
            }
            if self.playing {
                self.pos += (end - done) as u64;
                if self.pos >= self.song.length_frames {
                    self.pos = 0;
                    self.next_event = 0;
                }
            }
            done = end;
        }
    }
}

impl jack::ProcessHandler for Processor {
    fn process(&mut self, _: &Client, ps: &ProcessScope) -> Control {
        let t0 = monotonic_ns();
        let latency = self.shared.latency_frames.load(Relaxed);
        let buffer = ps.n_frames();
        self.handle_commands(t0, latency, buffer);

        let len = (buffer as usize).min(SCRATCH_FRAMES);
        self.render(len);

        let gain = self.gain;
        let peak = self.scratch[..len].iter().fold(0f32, |p, s| p.max(s.abs())) * gain;
        self.shared.peak_micro.fetch_max((peak * 1e6) as u32, Relaxed);
        let l = self.out_l.as_mut_slice(ps);
        let r = self.out_r.as_mut_slice(ps);
        for ((dl, dr), s) in l.iter_mut().zip(r.iter_mut()).zip(self.scratch[..len].iter()) {
            let v = s * gain;
            *dl = v;
            *dr = v;
        }

        self.shared.pos.store(self.pos, Relaxed);
        let took = monotonic_ns() - t0;
        self.shared.callback_max_ns.fetch_max(took, Relaxed);
        self.shared.callback_total_ns.fetch_add(took, Relaxed);
        self.shared.callbacks.fetch_add(1, Relaxed);
        Control::Continue
    }

    fn buffer_size(&mut self, _: &Client, size: jack::Frames) -> Control {
        self.shared.buffer.store(size, Relaxed);
        Control::Continue
    }
}

struct Notifications {
    shared: Arc<Shared>,
}

impl jack::NotificationHandler for Notifications {
    unsafe fn shutdown(&mut self, _: jack::ClientStatus, _: &str) {
        self.shared.server_gone.store(true, Relaxed);
    }

    fn xrun(&mut self, _: &Client) -> Control {
        self.shared.xruns.fetch_add(1, Relaxed);
        Control::Continue
    }
}

/// Must run at the start of `main`, before any thread exists.
pub fn prepare_process() {
    if std::env::var_os("PIPEWIRE_LATENCY").is_none() {
        // SAFETY: documented precondition: no other thread exists yet.
        unsafe { std::env::set_var("PIPEWIRE_LATENCY", format!("{REQUESTED_BUFFER}/48000")) };
    }
    let candidates = [
        format!(
            "/usr/lib/{}-linux-gnu/pipewire-0.3/jack/libjack.so.0",
            std::env::consts::ARCH
        ),
        "/usr/lib64/pipewire-0.3/jack/libjack.so.0".to_string(),
        "/usr/lib/pipewire-0.3/jack/libjack.so.0".to_string(),
    ];
    for path in candidates {
        // SAFETY: libjack's initialisers have no preconditions; the handle lives for the process.
        if let Ok(lib) = unsafe { libloading::Library::new(&path) } {
            std::mem::forget(lib);
            return;
        }
    }
}

/// A running test: audio up, and in key mode, the keyboard being read.
pub struct Spike {
    pub config: Config,
    pub song: Arc<Song>,
    pub shared: Arc<Shared>,
    pub rate: u32,
    commands: Mutex<rtrb::Producer<Command>>,
    rendered: Arc<Mutex<Vec<Rendered>>>,
    presses: Arc<Mutex<Vec<Press>>>,
    started: Instant,
    start_xruns: AtomicU32,
    output: String,
}

impl Spike {
    pub fn start(config: Config) -> Result<Arc<Self>, String> {
        std::fs::create_dir_all(&config.out)
            .map_err(|e| format!("{}: {e}", config.out.display()))?;
        let presses = match config.mode {
            Mode::Keys(_) => keyboard::spawn_readers(&keyboard::find_keyboards()?)?,
            Mode::Frames(_) => Arc::new(Mutex::new(Vec::new())),
        };

        let (client, _) = Client::new(CLIENT_NAME, ClientOptions::NO_START_SERVER)
            .map_err(|e| format!("no JACK server reachable: {e}"))?;
        let rate = client.sample_rate();
        let err = |e: jack::Error| format!("audio could not start: {e}");
        let out_l = client.register_port("out_l", AudioOut::default()).map_err(err)?;
        let out_r = client.register_port("out_r", AudioOut::default()).map_err(err)?;
        let names = [out_l.name().map_err(err)?, out_r.name().map_err(err)?];

        let song = Arc::new(Song::generate(rate));
        let shared = Arc::new(Shared::default());
        shared.buffer.store(client.buffer_size(), Relaxed);
        let (cmd_tx, cmd_rx) = rtrb::RingBuffer::new(RING);
        let (log_tx, log_rx) = rtrb::RingBuffer::new(RING);
        let processor = Processor {
            out_l,
            out_r,
            shared: shared.clone(),
            commands: cmd_rx,
            log: log_tx,
            song: song.clone(),
            voices: vec![Voice::default(); SONG_VOICES + PREVIEW_VOICES].into_boxed_slice(),
            scratch: vec![0.0; SCRATCH_FRAMES].into_boxed_slice(),
            next_event: 0,
            pos: 0,
            playing: false,
            age: 0,
            rate: rate as f32,
            gain: config.gain,
        };
        let client = client
            .activate_async(Notifications { shared: shared.clone() }, processor)
            .map_err(err)?;

        let c = client.as_client();
        let audio = Some("32 bit float mono audio");
        let sinks = c.ports(None, audio, PortFlags::IS_INPUT | PortFlags::IS_PHYSICAL);
        if sinks.is_empty() {
            return Err("no audio output to connect to".into());
        }
        for (i, ours) in names.iter().enumerate() {
            let dst = sinks.get(i).unwrap_or(&sinks[0]);
            c.connect_ports_by_name(ours, dst)
                .map_err(|e| format!("could not play into {dst}: {e}"))?;
        }

        let output = sinks.iter().take(2).cloned().collect::<Vec<_>>().join(" + ");
        let rendered = Arc::new(Mutex::new(Vec::with_capacity(4096)));
        spawn_housekeeping(client, names[0].clone(), log_rx, rendered.clone(), shared.clone());

        let spike = Arc::new(Self {
            config,
            song,
            shared,
            rate,
            commands: Mutex::new(cmd_tx),
            rendered,
            presses,
            started: Instant::now(),
            start_xruns: AtomicU32::new(0),
            output,
        });
        spike.spawn_finisher();
        if spike.config.transport == Transport::Playing {
            spike.send(Command::Play);
        }
        Ok(spike)
    }

    fn send(&self, cmd: Command) {
        let _ = self.commands.lock().unwrap().push(cmd);
    }

    /// The end of the UI's key path: everything before this call is what is being measured.
    pub fn note_on(&self, midi: u8) {
        self.send(Command::NoteOn { midi, t_rust_ns: monotonic_ns() });
    }

    pub fn note_off(&self, midi: u8) {
        self.send(Command::NoteOff { midi });
    }

    pub fn play(&self) {
        self.send(Command::Play);
    }

    pub fn rendered_count(&self) -> usize {
        self.shared.rendered.load(Relaxed)
    }

    /// Starts counting dropouts from now, so start-up isn't charged to the measured period.
    pub fn mark_measurement_start(&self) {
        self.start_xruns.store(self.shared.xruns.load(Relaxed), Relaxed);
    }

    /// Exits when key mode has its presses, and always within a time limit, so a hidden window
    /// can't leave a run hanging.
    fn spawn_finisher(self: &Arc<Self>) {
        let spike = self.clone();
        std::thread::spawn(move || {
            let limit = match spike.config.mode {
                Mode::Keys(_) => Duration::from_secs(30 * 60),
                Mode::Frames(seconds) => Duration::from_secs(seconds as u64 + 60),
            };
            loop {
                std::thread::sleep(Duration::from_millis(100));
                if let Mode::Keys(target) = spike.config.mode
                    && spike.rendered_count() >= target
                {
                    // Let the final note ring out, then stop.
                    std::thread::sleep(Duration::from_millis(400));
                    spike.finish(&[]);
                }
                if spike.started.elapsed() > limit {
                    eprintln!("time limit reached; writing what was measured");
                    spike.finish(&[]);
                }
            }
        });
    }

    /// Writes the logs and ends the process.
    pub fn finish(&self, frames: &[(f64, f64)]) -> ! {
        std::thread::sleep(Duration::from_millis(50));
        match self.write_logs(frames) {
            Ok(()) => println!("wrote {}", self.config.out.display()),
            Err(e) => {
                eprintln!("could not write logs: {e}");
                std::process::exit(1);
            }
        }
        std::process::exit(0);
    }

    fn write_logs(&self, frames: &[(f64, f64)]) -> std::io::Result<()> {
        let dir: PathBuf = self.config.out.clone();
        let mut presses = String::from("t_ns,code\n");
        // Several devices append to this log, so it isn't necessarily in time order.
        let mut sorted = self.presses.lock().unwrap().clone();
        sorted.sort_by_key(|p| p.t_ns);
        for p in &sorted {
            let _ = writeln!(presses, "{},{}", p.t_ns, p.code);
        }
        std::fs::write(dir.join("presses.csv"), presses)?;

        let mut rendered =
            String::from("midi,t_rust_ns,t_callback_ns,latency_frames,buffer\n");
        for r in self.rendered.lock().unwrap().iter() {
            let _ = writeln!(
                rendered,
                "{},{},{},{},{}",
                r.midi, r.t_rust_ns, r.t_callback_ns, r.latency_frames, r.buffer
            );
        }
        std::fs::write(dir.join("rendered.csv"), rendered)?;

        if !frames.is_empty() {
            let mut out = String::from("interval_ms,draw_ms\n");
            for (interval, draw) in frames {
                let _ = writeln!(out, "{interval},{draw}");
            }
            std::fs::write(dir.join("frames.csv"), out)?;
        }

        let s = &self.shared;
        let callbacks = s.callbacks.load(Relaxed).max(1);
        let stats = format!(
            "rate={}\nbuffer={}\nlatency_frames={}\nxruns_total={}\nxruns_measured={}\n\
             callback_mean_us={:.1}\ncallback_max_us={:.1}\nserver_gone={}\ngain={}\npeak={:.6}\noutput={}\n",
            self.rate,
            s.buffer.load(Relaxed),
            s.latency_frames.load(Relaxed),
            s.xruns.load(Relaxed),
            s.xruns.load(Relaxed) - self.start_xruns.load(Relaxed),
            s.callback_total_ns.load(Relaxed) as f64 / callbacks as f64 / 1000.0,
            s.callback_max_ns.load(Relaxed) as f64 / 1000.0,
            s.server_gone.load(Relaxed),
            self.config.gain,
            s.peak_micro.load(Relaxed) as f64 / 1e6,
            self.output,
        );
        std::fs::write(dir.join("stats.txt"), stats)
    }
}

/// Owns the JACK client: refreshes the reported latency and moves log entries off the audio ring.
fn spawn_housekeeping<N, P>(
    client: jack::AsyncClient<N, P>,
    out_port: String,
    mut log: rtrb::Consumer<Rendered>,
    rendered: Arc<Mutex<Vec<Rendered>>>,
    shared: Arc<Shared>,
) where
    N: jack::NotificationHandler + Send + 'static,
    P: jack::ProcessHandler + Send + 'static,
{
    std::thread::spawn(move || {
        let mut ticks = 0u32;
        loop {
            while let Ok(r) = log.pop() {
                rendered.lock().unwrap().push(r);
            }
            if ticks % 20 == 0 {
                let c = client.as_client();
                if let Some(p) = c.port_by_name(&out_port) {
                    let latency = p.get_latency_range(LatencyType::Playback).1;
                    shared.latency_frames.store(latency, Relaxed);
                }
            }
            ticks = ticks.wrapping_add(1);
            std::thread::sleep(Duration::from_millis(10));
        }
    });
}
