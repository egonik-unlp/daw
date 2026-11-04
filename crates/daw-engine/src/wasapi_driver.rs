//! WASAPI driver through `cpal`: the default output device in shared mode. Windows only.
//!
//! The callback is kept to the platform-free pieces, which are tested on every platform:
//! [`Interleaver`] renders the cycle into cpal's interleaved buffer, and [`GapDetector`] counts
//! dropouts, which WASAPI doesn't report for output.

use std::fmt::Display;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering::Relaxed;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, OutputCallbackInfo, SampleFormat, StreamConfig, StreamInstant};

use crate::Shared;
use crate::cycle::Cycle;
use crate::gaps::GapDetector;
use crate::interleave::Interleaver;

pub const STOPPED_MESSAGE: &str = "Audio stopped because the sound output went away. You can keep writing. \
     Reconnect it and reopen the app to hear your song.";

const NO_DEVICE: &str = "Audio is off: no speakers or headphones were found. You can keep writing. \
     Connect an output and reopen the app to hear your song.";

fn cannot_open(reason: impl Display) -> String {
    format!(
        "Audio is off: the sound output couldn't be opened ({reason}). You can keep writing. \
         Close other apps that use sound and reopen the app."
    )
}

/// Nothing to prepare on Windows.
pub fn prepare_process() {}

/// The default output and the format to open it with.
pub struct Opened {
    device: cpal::Device,
    config: StreamConfig,
}

/// Finds the default output and a format for it. The error is meant to be shown as it is.
pub fn open() -> Result<Opened, String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or_else(|| NO_DEVICE.to_string())?;
    let default = device.default_output_config().map_err(cannot_open)?;
    // Shared mode mixes in 32-bit float, so the default is nearly always it already.
    let chosen = if default.sample_format() == SampleFormat::F32 {
        default
    } else {
        device
            .supported_output_configs()
            .map_err(cannot_open)?
            .filter(|range| range.sample_format() == SampleFormat::F32)
            .find_map(|range| range.try_with_sample_rate(default.sample_rate()))
            .ok_or_else(|| cannot_open("it doesn't take 32-bit float samples"))?
    };
    let config = StreamConfig {
        channels: chosen.channels(),
        sample_rate: chosen.sample_rate(),
        buffer_size: BufferSize::Default,
    };
    if let Ok(description) = device.description() {
        log::info!("playing on {} at {} Hz, {} channels", description.name(), config.sample_rate, config.channels);
    }
    Ok(Opened { device, config })
}

/// How far ahead of being heard a callback's first frame is, in frames.
fn frames_ahead(info: &OutputCallbackInfo, rate: u32) -> u32 {
    let t = info.timestamp();
    let ahead = t.playback.duration_since(t.callback);
    u32::try_from(ahead.as_nanos() * rate as u128 / 1_000_000_000).unwrap_or(u32::MAX)
}

impl Opened {
    pub fn rate(&self) -> u32 {
        self.config.sample_rate
    }

    /// Builds the stream around the cycle and starts it.
    pub fn start(self, cycle: Cycle, shared: Arc<Shared>) -> Result<Output, String> {
        let channels = self.config.channels as usize;
        let rate = self.config.sample_rate;
        let latency_frames = Arc::new(AtomicU32::new(0));

        let mut cycle = cycle;
        let mut interleaver = Interleaver::new();
        let mut gaps = GapDetector::new(rate);
        let mut origin: Option<StreamInstant> = None;
        let (data_shared, data_latency) = (shared.clone(), latency_frames.clone());
        let data = move |out: &mut [f32], info: &OutputCallbackInfo| {
            let frames = out.len() / channels.max(1);
            data_shared.buffer_size.store(frames as u32, Relaxed);
            data_latency.store(frames_ahead(info, rate), Relaxed);
            let playback = info.timestamp().playback;
            let since = playback.duration_since(*origin.get_or_insert(playback));
            if gaps.check(i64::try_from(since.as_nanos()).unwrap_or(i64::MAX), frames) {
                data_shared.dropouts.fetch_add(1, Relaxed);
            }
            interleaver.fill(out, channels, |l, r| cycle.process(l, r));
        };

        // cpal can call this on the audio thread, so it only touches atomics.
        let error_shared = shared;
        let error = move |e: cpal::Error| match e.kind() {
            // The device went away, or Windows moved the default elsewhere and this stream has to
            // be rebuilt. Either way it has stopped.
            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated | ErrorKind::HostUnavailable => {
                error_shared.server_gone.store(true, Relaxed);
            }
            // Any other stream error is a likely glitch.
            _ => {
                error_shared.dropouts.fetch_add(1, Relaxed);
            }
        };

        let stream = self
            .device
            .build_output_stream::<f32, _, _>(self.config, data, error, None)
            .map_err(cannot_open)?;
        stream.play().map_err(cannot_open)?;
        Ok(Output { _stream: stream, latency_frames })
    }
}

/// The running stream. Dropping it stops audio.
pub struct Output {
    _stream: cpal::Stream,
    latency_frames: Arc<AtomicU32>,
}

impl Output {
    /// The callback keeps the latency current, so there is nothing to re-read.
    pub fn refresh(&mut self) {}

    pub fn latency_frames(&self) -> u32 {
        self.latency_frames.load(Relaxed)
    }
}
