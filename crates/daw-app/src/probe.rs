//! Measures key press to sound in the real app, the same way the UI test did: timestamps of real
//! key presses against the first period of each preview. Runs only when
//! `DAW_PREVIEW_PROBE=<folder>` is set, and logs only the seven test keys. The folder's logs read
//! with `ui-tech-analyze` in `spikes/ui-tech`.
//!
//! On Linux the presses come from evdev with the kernel's timestamps. On Windows they come from a
//! low-level keyboard hook, timestamped when Windows hands the key to user mode, which leaves out
//! the kernel's part of the path. Both log the keys by the same codes, which are evdev's and the
//! keyboard's scan codes alike for these keys.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use daw_engine::{Shared, monotonic_ns};

/// A S D F G H J.
const TEST_KEYS: [u16; 7] = [30, 31, 32, 33, 34, 35, 36];
const WAIT_FOR_PREVIEW: Duration = Duration::from_millis(200);
const PRESSES_HEADER: &str = "t_ns,code";

pub struct Probe {
    folder: PathBuf,
    shared: Arc<Shared>,
}

fn append(path: &Path, header: &str, line: &str) -> std::io::Result<()> {
    let is_new = !path.exists();
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    // One write per row: threads watching overlapping notes append at once, and `writeln!` writes the
    // line and its newline separately, which joined rows together.
    let row = if is_new { format!("{header}\n{line}\n") } else { format!("{line}\n") };
    file.write_all(row.as_bytes())
}

#[cfg(target_os = "linux")]
mod keys {
    use std::fs::File;
    use std::io::Read;
    use std::os::fd::AsRawFd;
    use std::path::PathBuf;

    use super::{PRESSES_HEADER, TEST_KEYS, append};

    const EV_KEY: u16 = 1;
    const KEY_DOWN: i32 = 1;
    const INPUT_EVENT_SIZE: usize = 24;
    /// `EVIOCSCLOCKID`: `_IOW('E', 0xa0, int)`.
    const EVIOCSCLOCKID: libc::c_ulong = 0x4004_45a0;

    fn read_keyboard(device: PathBuf, folder: PathBuf) {
        let Ok(mut file) = File::open(&device) else {
            log::warn!("the probe can't read {}", device.display());
            return;
        };
        let clock: libc::c_int = libc::CLOCK_MONOTONIC;
        // SAFETY: the fd is open and `clock` outlives the call; the kernel only reads the int.
        if unsafe { libc::ioctl(file.as_raw_fd(), EVIOCSCLOCKID, &clock) } != 0 {
            log::warn!("the probe can't set the clock of {}", device.display());
            return;
        }
        log::info!("probe reading {}", device.display());
        std::thread::spawn(move || {
            let path = folder.join("presses.csv");
            let mut buf = [0u8; INPUT_EVENT_SIZE * 64];
            while let Ok(n) = file.read(&mut buf) {
                for e in buf[..n].chunks_exact(INPUT_EVENT_SIZE) {
                    let sec = i64::from_ne_bytes(e[0..8].try_into().unwrap());
                    let usec = i64::from_ne_bytes(e[8..16].try_into().unwrap());
                    let kind = u16::from_ne_bytes(e[16..18].try_into().unwrap());
                    let code = u16::from_ne_bytes(e[18..20].try_into().unwrap());
                    let value = i32::from_ne_bytes(e[20..24].try_into().unwrap());
                    if kind == EV_KEY && value == KEY_DOWN && TEST_KEYS.contains(&code) {
                        let t_ns = sec * 1_000_000_000 + usec * 1_000;
                        let _ = append(&path, PRESSES_HEADER, &format!("{t_ns},{code}"));
                    }
                }
            }
        });
    }

    /// Reads every keyboard. False if none could be found.
    pub fn read_keyboards(folder: &std::path::Path) -> bool {
        let Ok(entries) = std::fs::read_dir("/dev/input/by-path") else {
            return false;
        };
        let mut devices: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with("-event-kbd"))
            .filter_map(|p| p.canonicalize().ok())
            .collect();
        devices.sort();
        devices.dedup();
        for device in devices {
            read_keyboard(device, folder.to_path_buf());
        }
        true
    }
}

#[cfg(windows)]
mod keys {
    use std::path::Path;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::mpsc::{Sender, channel};

    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, SetWindowsHookExW,
        WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    use super::{PRESSES_HEADER, TEST_KEYS, append};

    /// Presses on their way to the writer thread, as (time, code). The hook must return quickly, so
    /// it doesn't write the file itself.
    static PRESSES: OnceLock<Sender<(i64, u16)>> = OnceLock::new();
    /// Which test keys are down, so that auto-repeat isn't logged as new presses.
    static HELD: [AtomicBool; 7] = [const { AtomicBool::new(false) }; 7];

    unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let t_ns = daw_engine::monotonic_ns();
        if code == HC_ACTION as i32 {
            // SAFETY: for `HC_ACTION`, `lparam` points to the event's `KBDLLHOOKSTRUCT`.
            let key = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let scan = key.scanCode as u16;
            let injected = key.flags & LLKHF_INJECTED != 0;
            if let Some(i) = TEST_KEYS.iter().position(|&k| k == scan).filter(|_| !injected) {
                let message = wparam as u32;
                if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
                    if !HELD[i].swap(true, Relaxed)
                        && let Some(presses) = PRESSES.get()
                    {
                        let _ = presses.send((t_ns, scan));
                    }
                } else if message == WM_KEYUP || message == WM_SYSKEYUP {
                    HELD[i].store(false, Relaxed);
                }
            }
        }
        // SAFETY: passes the event on unchanged, as every hook must.
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }

    /// Installs the hook on a thread of its own, which must pump messages for it to be called.
    pub fn read_keyboards(folder: &Path) -> bool {
        let (presses, received) = channel::<(i64, u16)>();
        if PRESSES.set(presses).is_err() {
            return true;
        }
        let path = folder.join("presses.csv");
        std::thread::spawn(move || {
            for (t_ns, code) in received {
                let _ = append(&path, PRESSES_HEADER, &format!("{t_ns},{code}"));
            }
        });
        std::thread::spawn(|| {
            // SAFETY: a global low-level hook needs no module or thread; `hook` matches `HOOKPROC`.
            let installed = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), std::ptr::null_mut(), 0) };
            if installed.is_null() {
                log::warn!("the probe can't install its keyboard hook");
                return;
            }
            log::info!("probe reading the keyboard through a low-level hook");
            // SAFETY: `MSG` is plain data, and a zeroed one is valid to be written into.
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            // SAFETY: `msg` is a valid out-pointer; the loop only pumps, so the hook gets called.
            while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {}
        });
        true
    }
}

impl Probe {
    /// `Some` when the environment asks for measuring.
    pub fn from_env(shared: Arc<Shared>) -> Option<Self> {
        let folder = PathBuf::from(std::env::var_os("DAW_PREVIEW_PROBE")?);
        if let Err(e) = std::fs::create_dir_all(&folder) {
            log::warn!("the probe can't use {}: {e}", folder.display());
            return None;
        }
        if !keys::read_keyboards(&folder) {
            return None;
        }
        Some(Self { folder, shared })
    }

    /// Call just before sending a preview command, with the count read at that moment.
    pub fn watch(&self, pitch: u8, latency_frames: u32, buffer: u32, rate: u32) {
        let shared = self.shared.clone();
        let folder = self.folder.clone();
        let t_rust_ns = monotonic_ns();
        let started_before = shared.previews_started.load(Relaxed);
        std::thread::spawn(move || {
            let begun = std::time::Instant::now();
            while shared.previews_started.load(Relaxed) == started_before {
                if begun.elapsed() > WAIT_FOR_PREVIEW {
                    return;
                }
                std::thread::sleep(Duration::from_micros(200));
            }
            let t_callback_ns = shared.last_preview_ns.load(Relaxed);
            let line = format!("{pitch},{t_rust_ns},{t_callback_ns},{latency_frames},{buffer}");
            let _ = append(&folder.join("rendered.csv"), "midi,t_rust_ns,t_callback_ns,latency_frames,buffer", &line);
            let dropouts = shared.dropouts.load(Relaxed);
            let stats = format!("rate={rate}\nbuffer={buffer}\nlatency_frames={latency_frames}\nxruns_total={dropouts}\n");
            let _ = std::fs::write(folder.join("stats.txt"), stats);
        });
    }
}
