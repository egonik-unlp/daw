//! Planar rendering into an interleaved output buffer of any size and channel count, without
//! allocating. Drivers whose callback hands over one interleaved buffer (WASAPI through `cpal`) use
//! it; it is platform-free so that it is built and tested everywhere.

/// The most frames rendered in one go. Longer callbacks are rendered in several chunks, which gives
/// the same sound because rendering doesn't depend on buffer size.
pub const CHUNK_FRAMES: usize = 4096;

pub struct Interleaver {
    left: Box<[f32]>,
    right: Box<[f32]>,
}

impl Default for Interleaver {
    fn default() -> Self {
        Self::new()
    }
}

impl Interleaver {
    /// Allocates the scratch buffers. Off the audio thread.
    pub fn new() -> Self {
        Self { left: vec![0.0; CHUNK_FRAMES].into(), right: vec![0.0; CHUNK_FRAMES].into() }
    }

    /// Fills `out`, which holds `channels` samples per frame, with what `render` writes into a left
    /// and a right buffer of equal length. Left and right go to the first two channels and any
    /// further channels are silent. A single channel gets the average of the two. Samples after the
    /// last whole frame are silent.
    pub fn fill(&mut self, out: &mut [f32], channels: usize, mut render: impl FnMut(&mut [f32], &mut [f32])) {
        if channels == 0 {
            out.fill(0.0);
            return;
        }
        let whole = out.len() / channels * channels;
        out[whole..].fill(0.0);
        for block in out[..whole].chunks_mut(CHUNK_FRAMES * channels) {
            let frames = block.len() / channels;
            let (left, right) = (&mut self.left[..frames], &mut self.right[..frames]);
            render(left, right);
            for (i, frame) in block.chunks_exact_mut(channels).enumerate() {
                if channels == 1 {
                    frame[0] = 0.5 * (left[i] + right[i]);
                } else {
                    frame[0] = left[i];
                    frame[1] = right[i];
                    frame[2..].fill(0.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for the cycle: a different value on every frame and channel, continuing from one
    /// call to the next like a real render.
    struct Counter(f32);

    impl Counter {
        fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
            for (l, r) in l.iter_mut().zip(r.iter_mut()) {
                *l = self.0;
                *r = -self.0;
                self.0 += 1.0;
            }
        }
    }

    fn planar(frames: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        Counter(0.0).render(&mut l, &mut r);
        (l, r)
    }

    /// Interleaves `frames` frames using callbacks of `size` frames.
    fn interleaved(frames: usize, size: usize, channels: usize) -> Vec<f32> {
        let mut x = Interleaver::new();
        let mut counter = Counter(0.0);
        let mut all = Vec::new();
        let mut done = 0;
        while done < frames {
            let n = size.min(frames - done);
            let mut out = vec![f32::NAN; n * channels];
            x.fill(&mut out, channels, |l, r| counter.render(l, r));
            all.extend(out);
            done += n;
        }
        all
    }

    #[test]
    fn stereo_matches_a_planar_render_at_any_callback_size() {
        let frames = 20_000;
        let (l, r) = planar(frames);
        for size in [1, 7, 256, 480, 4096, 4097, 10_000] {
            let out = interleaved(frames, size, 2);
            for i in 0..frames {
                assert_eq!((out[2 * i], out[2 * i + 1]), (l[i], r[i]), "callbacks of {size}, frame {i}");
            }
        }
    }

    #[test]
    fn a_song_sounds_the_same_interleaved() {
        use std::sync::Arc;

        use daw_model::time::TICKS_PER_BEAT;
        use daw_model::{Note, NoteId, Song, Track, TrackId, TrackKind};

        use crate::{Command, Cycle, Shared};

        const RATE: u32 = 48_000;
        let mut track = Track::new(TrackId(1), "Lead", TrackKind::Instrument);
        for i in 0..16u64 {
            let (start, len) = (i * TICKS_PER_BEAT / 2, TICKS_PER_BEAT / 2);
            track.notes.push(Note { id: NoteId(i + 1), pitch: 48 + (i * 5 % 24) as u8, start, len, strength: 0.8 });
        }
        let song = Song { tracks: vec![Arc::new(track)], ..Song::default() };
        let cycle = || {
            let compiled = Arc::new(daw_dsp::compile(&song, RATE));
            let (cycle, mut control) = Cycle::new(Arc::new(Shared::default()), compiled);
            assert!(control.commands.push(Command::PlayFrom(0)).is_ok());
            (cycle, control)
        };
        let frames = 2 * RATE as usize;

        let (mut planar, _keep) = cycle();
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        for (l, r) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
            planar.process(l, r);
        }
        assert!(l.iter().any(|s| s.abs() > 0.01), "the song is audible");

        for size in [441, 6_000] {
            let (mut live, _keep) = cycle();
            let mut x = Interleaver::new();
            let mut out = Vec::with_capacity(frames * 2);
            while out.len() < frames * 2 {
                let mut block = vec![0.0; size.min(frames - out.len() / 2) * 2];
                x.fill(&mut block, 2, |l, r| live.process(l, r));
                out.extend(block);
            }
            for i in 0..frames {
                let (a, b) = ((out[2 * i], out[2 * i + 1]), (l[i], r[i]));
                assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6, "callbacks of {size}, frame {i}");
            }
        }
    }

    #[test]
    fn extra_channels_are_silent() {
        let (l, r) = planar(5_000);
        let out = interleaved(5_000, 1_000, 6);
        for (i, frame) in out.chunks_exact(6).enumerate() {
            assert_eq!(frame, [l[i], r[i], 0.0, 0.0, 0.0, 0.0]);
        }
    }

    #[test]
    fn one_channel_gets_the_average() {
        let mut x = Interleaver::new();
        let mut out = [f32::NAN; 3];
        x.fill(&mut out, 1, |l, r| {
            l.copy_from_slice(&[1.0, 2.0, 3.0]);
            r.copy_from_slice(&[3.0, 2.0, 1.0]);
        });
        assert_eq!(out, [2.0, 2.0, 2.0]);
    }

    #[test]
    fn a_partial_frame_is_silent() {
        let mut x = Interleaver::new();
        let mut out = [f32::NAN; 5];
        x.fill(&mut out, 2, |l, r| {
            l.fill(1.0);
            r.fill(1.0);
        });
        assert_eq!(out, [1.0, 1.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn no_channels_means_silence() {
        let mut x = Interleaver::new();
        let mut out = [f32::NAN; 4];
        x.fill(&mut out, 0, |_, _| panic!("nothing to render"));
        assert_eq!(out, [0.0; 4]);
    }
}
