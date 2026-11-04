//! A generated 8-track test song at realistic note density. Fixed seed, so every run plays and
//! draws the same notes.

pub const TRACKS: usize = 8;
pub const BPM: f64 = 120.0;
pub const BARS: u32 = 400;

#[derive(Debug, Clone, Copy)]
pub struct Note {
    pub track: u8,
    pub midi: u8,
    /// In sixteenths from the start of the song.
    pub start: u32,
    pub len: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Event {
    pub frame: u64,
    pub on: bool,
    pub tag: u32,
    pub midi: u8,
}

pub struct Song {
    pub notes: Vec<Note>,
    pub events: Vec<Event>,
    pub length_frames: u64,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self, below: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(11);
        ((self.0 >> 33) as u32) % below
    }
}

const SCALE: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

fn scale_note(base: u8, degree: u32) -> u8 {
    base + 12 * (degree / 7) as u8 + SCALE[(degree % 7) as usize]
}

fn notes() -> Vec<Note> {
    let mut rng = Rng(0x00C0_FFEE);
    let mut out = Vec::new();
    for bar in 0..BARS {
        let s = bar * 16;
        // Tracks 0–2: held chords, 3–4 notes each.
        for track in 0..3u8 {
            let root = rng.next(7);
            for k in 0..(3 + rng.next(2)) {
                let midi = scale_note(48 + 12 * (track % 2), root + k * 2);
                out.push(Note { track, midi, start: s, len: 16 });
            }
        }
        // Track 3: bass in eighths.
        for i in 0..8 {
            let midi = scale_note(28, rng.next(7));
            out.push(Note { track: 3, midi, start: s + i * 2, len: 2 });
        }
        // Tracks 4–5: arpeggios in sixteenths.
        for track in 4..6u8 {
            for i in 0..16 {
                let midi = scale_note(60, rng.next(14));
                out.push(Note { track, midi, start: s + i, len: 1 });
            }
        }
        // Track 6: a melody with mixed lengths.
        let mut i = 0;
        while i < 16 {
            let len = [1, 2, 2, 4][rng.next(4) as usize];
            let midi = scale_note(67, rng.next(10));
            out.push(Note { track: 6, midi, start: s + i, len });
            i += len;
        }
        // Track 7: drum-like short hits in sixteenths.
        for i in 0..16 {
            out.push(Note { track: 7, midi: 36 + (i % 4) as u8, start: s + i, len: 1 });
        }
    }
    out
}

impl Song {
    pub fn generate(rate: u32) -> Self {
        let notes = notes();
        let frames_per_sixteenth = 60.0 / BPM / 4.0 * rate as f64;
        let frame = |sixteenths: u32| (sixteenths as f64 * frames_per_sixteenth) as u64;
        let mut events = Vec::with_capacity(notes.len() * 2);
        for n in &notes {
            let tag = ((n.track as u32) << 8) | n.midi as u32;
            events.push(Event { frame: frame(n.start), on: true, tag, midi: n.midi });
            events.push(Event {
                frame: frame(n.start + n.len) - 1,
                on: false,
                tag,
                midi: n.midi,
            });
        }
        events.sort_by_key(|e| (e.frame, e.on));
        Self { notes, events, length_frames: frame(BARS * 16) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_is_realistic_and_events_are_sorted() {
        let song = Song::generate(48_000);
        let per_bar = song.notes.len() as f64 / BARS as f64;
        assert!((60.0..90.0).contains(&per_bar), "{per_bar} notes per bar");
        assert!(song.events.windows(2).all(|w| w[0].frame <= w[1].frame));
        assert_eq!(song.length_frames, 400 * 2 * 48_000);
    }
}
