//! Moving between a processor's input and its output without a click, when it's bypassed or brought
//! back. Moves a fixed step per sample, so where a buffer ends has no effect on it.

const FADE_SECONDS: f32 = 0.005;

pub struct BypassFade {
    /// How much of the processed sound is heard, from 0 to 1.
    wet: f32,
    step: f32,
}

impl BypassFade {
    pub fn new(rate: u32, bypassed: bool) -> Self {
        Self { wet: if bypassed { 0.0 } else { 1.0 }, step: 1.0 / (FADE_SECONDS * rate as f32) }
    }

    pub fn snap(&mut self, bypassed: bool) {
        self.wet = if bypassed { 0.0 } else { 1.0 };
    }

    /// True when only the input is being heard and nothing is about to change that.
    pub fn is_settled_dry(&self, bypassed: bool) -> bool {
        bypassed && self.wet == 0.0
    }

    /// The share of processed sound in the next sample.
    #[inline]
    pub fn next(&mut self, bypassed: bool) -> f32 {
        self.wet = if bypassed { (self.wet - self.step).max(0.0) } else { (self.wet + self.step).min(1.0) };
        self.wet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_about_five_milliseconds_and_lands_exactly() {
        let mut f = BypassFade::new(48_000, false);
        assert_eq!(f.next(false), 1.0);
        let mut frames = 0;
        while !f.is_settled_dry(true) {
            f.next(true);
            frames += 1;
        }
        assert!((239..=241).contains(&frames), "{frames}");
        assert_eq!(f.next(false), f.step);
    }
}
