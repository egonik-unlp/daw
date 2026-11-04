//! JACK driver, served by PipeWire through `pipewire-jack`: one client with two outputs, whose
//! process callback runs the shared [`Cycle`] on the ports' buffers. Linux only.

use std::process::Command as Process;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use jack::{AudioOut, Client, ClientOptions, Control as JackControl, LatencyType, Port, PortFlags, ProcessScope};

use crate::Shared;
use crate::cycle::Cycle;

pub const CLIENT_NAME: &str = "daw";
/// Buffer size requested from PipeWire (`PIPEWIRE_LATENCY`), set before the client opens.
pub const REQUESTED_BUFFER: u32 = 256;
const AUDIO_PORTS: &str = "32 bit float mono audio";

struct Processor {
    out_l: Port<AudioOut>,
    out_r: Port<AudioOut>,
    shared: Arc<Shared>,
    cycle: Cycle,
}

impl jack::ProcessHandler for Processor {
    fn process(&mut self, _: &Client, ps: &ProcessScope) -> JackControl {
        self.cycle.process(self.out_l.as_mut_slice(ps), self.out_r.as_mut_slice(ps));
        JackControl::Continue
    }

    fn buffer_size(&mut self, _: &Client, size: jack::Frames) -> JackControl {
        self.shared.buffer_size.store(size, Relaxed);
        JackControl::Continue
    }
}

struct Notifications {
    shared: Arc<Shared>,
}

impl jack::NotificationHandler for Notifications {
    unsafe fn shutdown(&mut self, _: jack::ClientStatus, _: &str) {
        self.shared.server_gone.store(true, Relaxed);
    }

    fn xrun(&mut self, _: &Client) -> JackControl {
        self.shared.dropouts.fetch_add(1, Relaxed);
        JackControl::Continue
    }
}

/// Must run at the start of `main`, before any thread exists: asks PipeWire's JACK layer for small
/// buffers, and loads its `libjack` so the app runs without the `pw-jack` wrapper. The `jack` crate
/// opens `libjack.so.0` by name later and gets the library already loaded under that soname.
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
            log::info!("using PipeWire's JACK library {path}");
            std::mem::forget(lib);
            return;
        }
    }
}

pub const STOPPED_MESSAGE: &str =
    "Audio stopped because the audio server went away. You can keep writing. Reopen the app to hear your song.";

/// The name PipeWire gives the default output's JACK ports. `None` if it can't be found, in which
/// case the first hardware output is used.
fn default_output_name() -> Option<String> {
    let output = Process::new("wpctl").args(["inspect", "@DEFAULT_AUDIO_SINK@"]).output().ok()?;
    parse_node_description(&String::from_utf8_lossy(&output.stdout))
}

fn parse_node_description(inspect: &str) -> Option<String> {
    inspect.lines().find_map(|line| {
        let value = line.trim_start_matches([' ', '*']).strip_prefix("node.description = ")?;
        Some(value.trim().trim_matches('"').to_string())
    })
}

/// The two ports to play into: the named device's if it has any, else the first available.
fn pick_outputs<'a>(ports: &'a [String], preferred: Option<&str>) -> Vec<&'a String> {
    let of_preferred: Vec<&String> = preferred
        .map(|name| ports.iter().filter(|p| p.split_once(':').is_some_and(|(d, _)| d == name)).collect())
        .unwrap_or_default();
    if of_preferred.is_empty() {
        ports.iter().take(2).collect()
    } else {
        of_preferred.into_iter().take(2).collect()
    }
}

/// A client that reached the server but isn't running yet.
pub struct Opened {
    client: Client,
}

/// Reaches the audio server. The error is meant to be shown to the user as it is.
pub fn open() -> Result<Opened, String> {
    let (client, _) = Client::new(CLIENT_NAME, ClientOptions::NO_START_SERVER).map_err(|e| {
        format!(
            "Audio is off: no audio server could be reached ({e}). \
             You can keep writing. To hear your song, install `pipewire-jack` and reopen the app."
        )
    })?;
    Ok(Opened { client })
}

fn off(e: jack::Error) -> String {
    format!("Audio is off: {e}")
}

impl Opened {
    pub fn rate(&self) -> u32 {
        self.client.sample_rate()
    }

    /// Registers the ports, starts the callback and connects to the default output.
    pub fn start(self, cycle: Cycle, shared: Arc<Shared>) -> Result<Output, String> {
        let client = self.client;
        let out_l = client.register_port("out_l", AudioOut::default()).map_err(off)?;
        let out_r = client.register_port("out_r", AudioOut::default()).map_err(off)?;
        let names = [out_l.name().map_err(off)?, out_r.name().map_err(off)?];
        shared.buffer_size.store(client.buffer_size(), Relaxed);
        let processor = Processor { out_l, out_r, shared: shared.clone(), cycle };
        let client = client.activate_async(Notifications { shared }, processor).map_err(off)?;
        let mut output = Output { client, out_port: names[0].clone(), latency_frames: 0 };
        output.connect(&names);
        output.refresh();
        Ok(output)
    }
}

/// The running client.
pub struct Output {
    client: jack::AsyncClient<Notifications, Processor>,
    out_port: String,
    latency_frames: u32,
}

impl Output {
    fn connect(&self, ours: &[String; 2]) {
        let c = self.client.as_client();
        let flags = PortFlags::IS_INPUT | PortFlags::IS_PHYSICAL;
        let ports = c.ports(None, Some(AUDIO_PORTS), flags);
        let preferred = default_output_name();
        let targets = pick_outputs(&ports, preferred.as_deref());
        let Some(first) = targets.first() else {
            log::warn!("no audio output to connect to");
            return;
        };
        for (i, port) in ours.iter().enumerate() {
            let target = targets.get(i).unwrap_or(first);
            if let Err(e) = c.connect_ports_by_name(port, target) {
                log::warn!("could not play into {target}: {e}");
            }
        }
    }

    /// Re-reads the output latency, which changes when the server's settings do.
    pub fn refresh(&mut self) {
        if let Some(p) = self.client.as_client().port_by_name(&self.out_port) {
            self.latency_frames = p.get_latency_range(LatencyType::Playback).1;
        }
    }

    pub fn latency_frames(&self) -> u32 {
        self.latency_frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_the_default_output_name() {
        let inspect = r#"id 51, type PipeWire:Interface:Node
    audio.channels = "2"
  * node.description = "Built-in Audio Analog Stereo"
  * node.name = "alsa_output.pci-0000_00_1f.3.analog-stereo"
"#;
        assert_eq!(
            parse_node_description(inspect).as_deref(),
            Some("Built-in Audio Analog Stereo")
        );
        assert_eq!(parse_node_description("nothing useful"), None);
    }

    #[test]
    fn it_prefers_the_default_output_and_falls_back_to_the_first() {
        let ports: Vec<String> = ["HDMI:playback_FL", "HDMI:playback_FR", "Speakers:playback_FL", "Speakers:playback_FR"]
            .map(String::from)
            .to_vec();
        let names = |v: Vec<&String>| v.into_iter().cloned().collect::<Vec<_>>();
        assert_eq!(names(pick_outputs(&ports, Some("Speakers"))), ports[2..4].to_vec());
        assert_eq!(names(pick_outputs(&ports, None)), ports[..2].to_vec());
        assert_eq!(names(pick_outputs(&ports, Some("Gone"))), ports[..2].to_vec());
    }

    #[test]
    fn a_device_name_is_matched_whole() {
        let ports = vec!["Speakers 2:playback_FL".to_string()];
        assert_eq!(pick_outputs(&ports, Some("Speakers")).len(), 1, "falls back to the only port");
        assert!(pick_outputs(&[], Some("Speakers")).is_empty());
    }
}
