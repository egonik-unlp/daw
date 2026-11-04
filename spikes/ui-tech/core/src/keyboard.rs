//! Reads kernel timestamps of real key presses from evdev, on `CLOCK_MONOTONIC`. Only the seven
//! test keys are kept, so the logs never hold anything else that was typed during a run.

use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::KEYS;

const EV_KEY: u16 = 1;
const KEY_DOWN: i32 = 1;
const INPUT_EVENT_SIZE: usize = 24;
/// `EVIOCSCLOCKID`: `_IOW('E', 0xa0, int)`.
const EVIOCSCLOCKID: libc::c_ulong = 0x4004_45a0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press {
    pub t_ns: i64,
    pub code: u16,
}

/// Every keyboard interface, or only `SPIKE_KBD` when set. One physical keyboard can expose several
/// interfaces, and which one carries a given key press depends on the keyboard.
pub fn find_keyboards() -> Result<Vec<PathBuf>, String> {
    if let Some(path) = std::env::var_os("SPIKE_KBD") {
        return Ok(vec![path.into()]);
    }
    let dir = Path::new("/dev/input/by-path");
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut devices: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with("-event-kbd"))
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    devices.sort();
    devices.dedup();
    Ok(devices)
}

/// Records presses of the test keys from every device it can open and warns about the others. Fails
/// if none can be read, because the measurement would then be meaningless.
pub fn spawn_readers(paths: &[PathBuf]) -> Result<Arc<Mutex<Vec<Press>>>, String> {
    let presses = Arc::new(Mutex::new(Vec::with_capacity(4096)));
    let mut opened = 0;
    for path in paths {
        match spawn_reader(path, presses.clone()) {
            Ok(()) => {
                println!("reading {}", path.display());
                opened += 1;
            }
            Err(e) => eprintln!("warning: presses on this device won't be seen: {e}"),
        }
    }
    if opened == 0 {
        return Err("no keyboard could be read; see README.md for access".to_string());
    }
    Ok(presses)
}

fn spawn_reader(path: &Path, log: Arc<Mutex<Vec<Press>>>) -> Result<(), String> {
    let mut device = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let clock: libc::c_int = libc::CLOCK_MONOTONIC;
    // SAFETY: the fd is open and `clock` outlives the call; the kernel only reads the int.
    let rc = unsafe { libc::ioctl(device.as_raw_fd(), EVIOCSCLOCKID, &clock) };
    if rc != 0 {
        return Err(format!(
            "could not set the evdev clock: {}",
            std::io::Error::last_os_error()
        ));
    }
    std::thread::spawn(move || {
        let mut buf = [0u8; INPUT_EVENT_SIZE * 64];
        while let Ok(n) = device.read(&mut buf) {
            let found = buf[..n].chunks_exact(INPUT_EVENT_SIZE).filter_map(parse_press);
            log.lock().unwrap().extend(found);
        }
    });
    Ok(())
}

/// Decodes one x86-64 `struct input_event`. Auto-repeat (value 2) and key-up (value 0) don't count.
fn parse_press(e: &[u8]) -> Option<Press> {
    let sec = i64::from_ne_bytes(e[0..8].try_into().ok()?);
    let usec = i64::from_ne_bytes(e[8..16].try_into().ok()?);
    let kind = u16::from_ne_bytes(e[16..18].try_into().ok()?);
    let code = u16::from_ne_bytes(e[18..20].try_into().ok()?);
    let value = i32::from_ne_bytes(e[20..24].try_into().ok()?);
    let wanted = kind == EV_KEY && value == KEY_DOWN && KEYS.iter().any(|(c, _)| *c == code);
    wanted.then_some(Press {
        t_ns: sec * 1_000_000_000 + usec * 1_000,
        code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: u16, code: u16, value: i32) -> [u8; 24] {
        let mut e = [0u8; 24];
        e[0..8].copy_from_slice(&5i64.to_ne_bytes());
        e[8..16].copy_from_slice(&250i64.to_ne_bytes());
        e[16..18].copy_from_slice(&kind.to_ne_bytes());
        e[18..20].copy_from_slice(&code.to_ne_bytes());
        e[20..24].copy_from_slice(&value.to_ne_bytes());
        e
    }

    #[test]
    fn keeps_only_presses_of_the_test_keys() {
        assert_eq!(
            parse_press(&event(EV_KEY, 30, 1)),
            Some(Press { t_ns: 5_000_250_000, code: 30 })
        );
        assert_eq!(parse_press(&event(EV_KEY, 30, 2)), None, "auto-repeat");
        assert_eq!(parse_press(&event(EV_KEY, 30, 0)), None, "key up");
        assert_eq!(parse_press(&event(EV_KEY, 16, 1)), None, "Q is not a test key");
        assert_eq!(parse_press(&event(4, 30, 1)), None, "not a key event");
    }
}
