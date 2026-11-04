//! One voice with the cost shape design.md plans for: 64 sine partials, noise, a filter and an
//! amplitude envelope. It exists to load the audio thread realistically. The product voice is
//! written separately in `daw-dsp`.

pub const PARTIALS: usize = 64;

#[derive(Clone)]
pub struct Voice {
    pub active: bool,
    pub released: bool,
    pub tag: u32,
    pub age: u64,
    sin: [f32; PARTIALS],
    cos: [f32; PARTIALS],
    step: [f32; PARTIALS],
    amp: [f32; PARTIALS],
    env: f32,
    attack: f32,
    release: f32,
    noise: u32,
    low: f32,
    band: f32,
    cutoff: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            active: false,
            released: false,
            tag: 0,
            age: 0,
            sin: [0.0; PARTIALS],
            cos: [0.0; PARTIALS],
            step: [0.0; PARTIALS],
            amp: [0.0; PARTIALS],
            env: 0.0,
            attack: 0.0,
            release: 0.0,
            noise: 1,
            low: 0.0,
            band: 0.0,
            cutoff: 0.0,
        }
    }
}

impl Voice {
    pub fn start(&mut self, midi: u8, tag: u32, age: u64, rate: f32) {
        let f0 = 440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0);
        for i in 0..PARTIALS {
            let f = f0 * (i + 1) as f32;
            let audible = f < rate * 0.45;
            self.sin[i] = 0.0;
            self.cos[i] = 1.0;
            self.step[i] = 2.0 * (std::f32::consts::PI * f / rate).sin();
            self.amp[i] = if audible { 0.25 / (i + 1) as f32 } else { 0.0 };
        }
        self.active = true;
        self.released = false;
        self.tag = tag;
        self.age = age;
        self.env = 0.0;
        self.attack = 1.0 / (0.002 * rate);
        self.release = (-1.0 / (0.08 * rate)).exp();
        self.noise = 0x9E37_79B9 ^ tag;
        self.low = 0.0;
        self.band = 0.0;
        self.cutoff = 2.0 * (std::f32::consts::PI * (f0 * 8.0).min(rate * 0.2) / rate).sin();
    }

    pub fn release(&mut self) {
        self.released = true;
    }

    /// Adds this voice into `out`, one sample at a time.
    pub fn render_add(&mut self, out: &mut [f32]) {
        if !self.active {
            return;
        }
        for sample in out {
            let mut sum = 0.0;
            for i in 0..PARTIALS {
                // Magic circle: stays bounded however long the note lasts.
                let s = self.sin[i] + self.step[i] * self.cos[i];
                let c = self.cos[i] - self.step[i] * s;
                self.sin[i] = s;
                self.cos[i] = c;
                sum += s * self.amp[i];
            }
            self.noise ^= self.noise << 13;
            self.noise ^= self.noise >> 17;
            self.noise ^= self.noise << 5;
            let noise = self.noise as i32 as f32 / i32::MAX as f32;

            let input = sum + noise * 0.01;
            self.low += self.cutoff * self.band;
            let high = input - self.low - 0.7 * self.band;
            self.band += self.cutoff * high;

            if self.released {
                self.env *= self.release;
                if self.env < 1e-4 {
                    self.active = false;
                }
            } else {
                self.env = (self.env + self.attack).min(1.0);
            }
            *sample += self.low * self.env;
            if !self.active {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_note_stays_bounded_and_release_ends_it() {
        let mut v = Voice::default();
        v.start(40, 1, 0, 48_000.0);
        let mut out = vec![0.0; 48_000 * 60];
        v.render_add(&mut out);
        let peak = out.iter().fold(0f32, |p, s| p.max(s.abs()));
        assert!(peak > 0.05 && peak < 4.0, "peak {peak}");
        v.release();
        let mut tail = vec![0.0; 48_000 * 2];
        v.render_add(&mut tail);
        assert!(!v.active);
    }

    #[test]
    fn partials_above_nyquist_are_silent() {
        let mut v = Voice::default();
        v.start(100, 1, 0, 48_000.0);
        assert_eq!(v.amp[PARTIALS - 1], 0.0);
    }
}
