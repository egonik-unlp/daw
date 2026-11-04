//! The four macros. Each is an ordinary setting from −1 to 1, with a table of how far it pushes other
//! settings, measured in control positions. They add to what's stored and never overwrite it:
//! `effective = clamp(base + Σ macro × weight)`. So moving a macro back restores the sound exactly,
//! and a deep edit made while a macro is away from zero is written back as a new base.
//!
//! These tables are meant to be tuned by ear.

use crate::registry::{PARAM_COUNT, PARAMS, ParamValues, index};

pub const MACROS: [usize; 4] = [index::MACRO_BRIGHT, index::MACRO_BODY, index::MACRO_PUNCH, index::MACRO_MOTION];

/// (macro, setting it moves, how far at full travel, as a share of that setting's control).
pub static MACRO_WEIGHTS: &[(usize, usize, f32)] = &[
    // Bright: how much of the upper part of the sound gets through.
    (index::MACRO_BRIGHT, index::FILTER_CUTOFF, 0.35),
    (index::MACRO_BRIGHT, index::HARMONIC_TILT, 0.3),
    (index::MACRO_BRIGHT, index::H05, 0.1),
    (index::MACRO_BRIGHT, index::H06, 0.12),
    (index::MACRO_BRIGHT, index::H07, 0.14),
    (index::MACRO_BRIGHT, index::H08, 0.16),
    (index::MACRO_BRIGHT, index::H09, 0.18),
    (index::MACRO_BRIGHT, index::H10, 0.2),
    (index::MACRO_BRIGHT, index::H11, 0.2),
    (index::MACRO_BRIGHT, index::H12, 0.2),
    (index::MACRO_BRIGHT, index::H13, 0.2),
    (index::MACRO_BRIGHT, index::H14, 0.2),
    (index::MACRO_BRIGHT, index::H15, 0.2),
    (index::MACRO_BRIGHT, index::H16, 0.2),
    // Body: the low harmonics, which give a note its weight.
    (index::MACRO_BODY, index::H01, 0.15),
    (index::MACRO_BODY, index::H02, 0.35),
    (index::MACRO_BODY, index::H03, 0.3),
    (index::MACRO_BODY, index::H04, 0.2),
    // Punch: how sharply a note starts and falls back. Shorter times sit further down their controls.
    (index::MACRO_PUNCH, index::AMP_ATTACK, -0.25),
    (index::MACRO_PUNCH, index::AMP_DECAY, -0.2),
    (index::MACRO_PUNCH, index::AMP_SUSTAIN, -0.35),
    (index::MACRO_PUNCH, index::FILTER_ATTACK, -0.2),
    (index::MACRO_PUNCH, index::FILTER_DECAY, -0.2),
    (index::MACRO_PUNCH, index::FILTER_ENV_AMOUNT, 0.15),
    // Motion: how much the sound moves while it holds.
    (index::MACRO_MOTION, index::LFO_PITCH, 0.1),
    (index::MACRO_MOTION, index::LFO_FILTER, 0.3),
    (index::MACRO_MOTION, index::LFO_AMP, 0.25),
    (index::MACRO_MOTION, index::UNISON_DETUNE, 0.3),
    (index::MACRO_MOTION, index::UNISON_SPREAD, 0.4),
];

/// How far the macros push each setting, given a way to read each macro's amount.
pub fn offsets(amount: impl Fn(usize) -> f32) -> [f32; PARAM_COUNT] {
    let mut pushed = [0.0; PARAM_COUNT];
    for &(macro_index, setting, weight) in MACRO_WEIGHTS {
        pushed[setting] += amount(macro_index) * weight;
    }
    pushed
}

/// What every setting really is once the macros have had their say.
pub fn effective(values: &ParamValues) -> ParamValues {
    let pushed = offsets(|m| values.get(m));
    let mut result = values.clone();
    for (i, def) in PARAMS.iter().enumerate() {
        if pushed[i] != 0.0 {
            result.0[i] = def.denormalize(def.normalize(values.get(i)) + pushed[i]);
        }
    }
    result
}

/// What to store so that this setting comes out at `desired`, with the macros where they are. It
/// can't always get there: a base can't leave its setting's range, so the far ends may be out of
/// reach until the macro moves.
pub fn base_for(values: &ParamValues, index: usize, desired: f32) -> f32 {
    let pushed = offsets(|m| values.get(m))[index];
    if pushed == 0.0 {
        return desired;
    }
    let def = &PARAMS[index];
    def.denormalize(def.normalize(desired) - pushed)
}

#[cfg(test)]
mod tests {
    use crate::registry::{ParamKind, Scope};

    use super::*;

    #[test]
    fn the_weights_move_only_what_a_macro_can_smoothly_move() {
        for &(m, setting, weight) in MACRO_WEIGHTS {
            assert!(MACROS.contains(&m));
            assert!(!MACROS.contains(&setting), "a macro can't move a macro");
            let def = &PARAMS[setting];
            assert_eq!(def.scope, Scope::Synth, "{}", def.id);
            assert_eq!(def.kind, ParamKind::Continuous, "{}", def.id);
            assert!(weight != 0.0 && weight.abs() <= 1.0, "{}", def.id);
        }
        for m in MACROS {
            assert!(MACRO_WEIGHTS.iter().any(|w| w.0 == m), "{} moves nothing", PARAMS[m].id);
            assert_eq!(PARAMS[m].level, 0, "macros are what shows first");
            assert_eq!(PARAMS[m].default, 0.0, "and they start in the middle");
        }
    }

    #[test]
    fn at_zero_macros_change_nothing_at_all() {
        let mut v = ParamValues::default();
        v.set(index::FILTER_CUTOFF, 1234.567);
        assert_eq!(effective(&v), v);
        assert_eq!(base_for(&v, index::FILTER_CUTOFF, 987.654), 987.654, "not even through rounding");
    }

    #[test]
    fn a_macro_pushes_its_settings_and_coming_back_restores_them() {
        let mut v = ParamValues::default();
        v.set(index::FILTER_CUTOFF, 1_000.0);
        let before = effective(&v);
        v.set(index::MACRO_BRIGHT, 1.0);
        assert!(effective(&v).get(index::FILTER_CUTOFF) > 1_000.0 * 2.0);
        v.set(index::MACRO_BRIGHT, -1.0);
        assert!(effective(&v).get(index::FILTER_CUTOFF) < 1_000.0 / 2.0);
        v.set(index::MACRO_BRIGHT, 0.0);
        assert_eq!(effective(&v), before);
    }

    #[test]
    fn effective_values_stay_in_range() {
        let mut v = ParamValues::default();
        for (m, amount) in MACROS.into_iter().zip([1.0, -1.0, 1.0, -1.0]) {
            v.set(m, amount);
        }
        let e = effective(&v);
        for (i, def) in PARAMS.iter().enumerate() {
            assert!((def.min..=def.max).contains(&e.get(i)), "{}", def.id);
        }
    }

    /// The spec's scenario: a manual edit is still there, and Body back restores the same settings.
    #[test]
    fn a_macro_keeps_a_deep_edit_as_its_starting_point() {
        let mut v = ParamValues::default();
        v.set(index::H03, 0.1);
        let edited = effective(&v);
        v.set(index::MACRO_BODY, 0.5);
        let moved = effective(&v);
        assert!((moved.get(index::H03) - (0.1 + 0.5 * 0.3)).abs() < 1e-5, "built on the edit: {}", moved.get(index::H03));
        v.set(index::MACRO_BODY, 0.0);
        assert_eq!(effective(&v), edited);
    }

    #[test]
    fn a_deep_edit_with_a_macro_away_from_zero_lands_where_it_was_put() {
        let mut v = ParamValues::default();
        v.set(index::MACRO_BODY, 0.5);
        let base = base_for(&v, index::H03, 0.6);
        v.set(index::H03, base);
        assert!((effective(&v).get(index::H03) - 0.6).abs() < 1e-5);
        assert!((v.get(index::H03) - 0.45).abs() < 1e-5, "the macro's share is taken out of what's stored");
    }
}
