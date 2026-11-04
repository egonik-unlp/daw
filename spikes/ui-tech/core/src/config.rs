//! Command-line settings for one measurement run.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Stop after this many notes have reached the audio thread.
    Keys(usize),
    /// Record timeline frame intervals for this many seconds. Tauri only.
    Frames(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Stopped,
    Playing,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub mode: Mode,
    pub transport: Transport,
    pub out: PathBuf,
    /// Linear output gain. The default is deliberately quiet: the measurements don't depend on
    /// loudness, and the machine's output may be turned all the way up.
    pub gain: f32,
}

impl Config {
    pub fn from_args() -> Result<Self, String> {
        let mut mode = None;
        let mut transport = Transport::Stopped;
        let mut out = None;
        let mut gain = 0.05;
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            let mut value = || args.next().ok_or(format!("{a} needs a value"));
            match a.as_str() {
                "--keys" => {
                    mode = Some(Mode::Keys(value()?.parse().map_err(|_| "bad --keys")?));
                }
                "--frames" => {
                    mode = Some(Mode::Frames(value()?.parse().map_err(|_| "bad --frames")?));
                }
                "--transport" => {
                    transport = match value()?.as_str() {
                        "stopped" => Transport::Stopped,
                        "playing" => Transport::Playing,
                        other => return Err(format!("bad --transport {other}")),
                    };
                }
                "--out" => out = Some(PathBuf::from(value()?)),
                "--gain" => gain = value()?.parse().map_err(|_| "bad --gain")?,
                other => return Err(format!("unknown argument {other}")),
            }
        }
        Ok(Self {
            mode: mode.ok_or("--keys N or --frames SECONDS is required")?,
            transport,
            out: out.ok_or("--out DIR is required")?,
            gain,
        })
    }
}
