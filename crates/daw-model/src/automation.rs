//! A setting changing over the song. A lane belongs to one setting and is saved by the setting's id,
//! with real values, so it reads the same if the registry's order changes. There's no list of
//! settings that can have one: any registered setting can.

use serde::{Deserialize, Serialize};

use crate::registry::{PARAMS, ParamDef, ParamKind, index_of};
use crate::text::SongProblem;
use crate::time::Tick;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LanePoint {
    pub tick: Tick,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lane {
    /// The setting's stable id.
    pub setting: String,
    /// In time order, with at most one point on any tick.
    pub points: Vec<LanePoint>,
}

/// Where a lane is at `at`, given its points as (time, control position).
///
/// A smooth setting moves in a straight line between points, in control positions, so a frequency
/// sweeps evenly by ear. A stepped one holds each point until the next. Before the first point and
/// after the last, either holds the nearest value.
pub fn position_at(points: &[(u64, f32)], at: u64, stepped: bool) -> Option<f32> {
    let next = points.partition_point(|(t, _)| *t <= at);
    let Some(&(before_time, before)) = next.checked_sub(1).and_then(|i| points.get(i)) else {
        return points.first().map(|(_, p)| *p);
    };
    let Some(&(after_time, after)) = points.get(next) else {
        return Some(before);
    };
    if stepped {
        return Some(before);
    }
    let share = (at - before_time) as f64 / (after_time - before_time) as f64;
    Some(before + (after - before) * share as f32)
}

impl Lane {
    /// The setting's position in the registry, if there is one by this id.
    pub fn index(&self) -> Option<usize> {
        index_of(&self.setting)
    }

    fn def(&self) -> Option<&'static ParamDef> {
        self.index().map(|i| &PARAMS[i])
    }

    /// A value this lane's setting can hold.
    fn legal(&self, value: f32) -> f32 {
        let Some(def) = self.def() else { return value };
        let v = value.clamp(def.min, def.max);
        match def.kind {
            ParamKind::Continuous => v,
            ParamKind::Stepped { .. } => v.round(),
        }
    }

    /// The setting's value at this tick. `None` if the lane has no points left.
    pub fn value_at(&self, tick: Tick) -> Option<f32> {
        let def = self.def()?;
        let points: Vec<(u64, f32)> = self.points.iter().map(|p| (p.tick, def.normalize(p.value))).collect();
        let stepped = matches!(def.kind, ParamKind::Stepped { .. });
        position_at(&points, tick, stepped).map(|position| def.denormalize(position))
    }

    /// Adds a point, or changes the one already on this tick.
    pub fn add_point(&mut self, tick: Tick, value: f32) {
        let value = self.legal(value);
        match self.points.binary_search_by_key(&tick, |p| p.tick) {
            Ok(i) => self.points[i].value = value,
            Err(i) => self.points.insert(i, LanePoint { tick, value }),
        }
    }

    /// Moves the point on `from`, stopping short of its neighbours so a drag can't swallow them.
    /// Returns where it landed, or `None` if there's no point on `from`.
    pub fn move_point(&mut self, from: Tick, to: Tick, value: f32) -> Option<Tick> {
        let i = self.points.binary_search_by_key(&from, |p| p.tick).ok()?;
        let lowest = if i == 0 { 0 } else { self.points[i - 1].tick + 1 };
        let highest = self.points.get(i + 1).map_or(Tick::MAX, |p| p.tick - 1);
        let tick = to.clamp(lowest, highest);
        let value = self.legal(value);
        self.points[i] = LanePoint { tick, value };
        Some(tick)
    }

    /// Returns false if there's no point on this tick.
    pub fn delete_point(&mut self, tick: Tick) -> bool {
        match self.points.binary_search_by_key(&tick, |p| p.tick) {
            Ok(i) => {
                self.points.remove(i);
                true
            }
            Err(_) => false,
        }
    }

    /// Why this lane can't be used, if it can't.
    pub fn problem(&self) -> Option<SongProblem> {
        let Some(index) = self.index() else {
            return Some(SongProblem::UnknownLaneSetting(self.setting.clone()));
        };
        if self.points.windows(2).any(|w| w[0].tick >= w[1].tick) {
            return Some(SongProblem::LaneOutOfOrder(index));
        }
        if self.points.iter().any(|p| !p.value.is_finite()) {
            return Some(SongProblem::LaneValue(index));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use crate::registry::index;

    use super::*;

    fn lane(setting: &str, points: &[(Tick, f32)]) -> Lane {
        Lane {
            setting: setting.to_string(),
            points: points.iter().map(|&(tick, value)| LanePoint { tick, value }).collect(),
        }
    }

    #[test]
    fn a_smooth_setting_moves_straight_between_points_and_holds_outside_them() {
        let l = lane("mix/level", &[(100, -60.0), (200, 0.0)]);
        assert_eq!(l.value_at(0), Some(-60.0), "before the first");
        assert_eq!(l.value_at(100), Some(-60.0));
        assert!((l.value_at(150).unwrap() + 30.0).abs() < 1e-3);
        assert_eq!(l.value_at(200), Some(0.0));
        assert_eq!(l.value_at(10_000), Some(0.0), "after the last");
    }

    #[test]
    fn an_exponential_setting_sweeps_evenly_by_ratio() {
        let l = lane("synth/filter.cutoff", &[(0, 100.0), (100, 10_000.0)]);
        assert!((l.value_at(50).unwrap() - 1_000.0).abs() < 1.0, "{:?}", l.value_at(50));
    }

    #[test]
    fn a_stepped_setting_holds_until_the_exact_point() {
        let l = lane("mix/eq.bypass", &[(0, 0.0), (1_000, 1.0), (2_000, 0.0)]);
        assert_eq!(l.value_at(999), Some(0.0));
        assert_eq!(l.value_at(1_000), Some(1.0));
        assert_eq!(l.value_at(1_999), Some(1.0));
        assert_eq!(l.value_at(2_000), Some(0.0));
    }

    #[test]
    fn a_lane_with_no_points_has_no_value() {
        assert_eq!(lane("mix/level", &[]).value_at(0), None);
    }

    #[test]
    fn points_stay_in_order_and_one_to_a_tick() {
        let mut l = lane("mix/level", &[]);
        l.add_point(200, -1.0);
        l.add_point(100, -2.0);
        l.add_point(200, -3.0);
        assert_eq!(l.points, vec![LanePoint { tick: 100, value: -2.0 }, LanePoint { tick: 200, value: -3.0 }]);
    }

    #[test]
    fn values_are_kept_legal() {
        let mut l = lane("mix/level", &[]);
        l.add_point(0, 500.0);
        assert_eq!(l.points[0].value, PARAMS[index::TRACK_LEVEL].max);
        let mut stepped = lane("synth/lfo.shape", &[]);
        stepped.add_point(0, 1.4);
        assert_eq!(stepped.points[0].value, 1.0);
    }

    #[test]
    fn moving_a_point_stops_short_of_its_neighbours() {
        let mut l = lane("mix/level", &[(100, 0.0), (200, 0.0), (300, 0.0)]);
        assert_eq!(l.move_point(200, 999, -6.0), Some(299));
        assert_eq!(l.points.len(), 3, "nothing swallowed");
        assert_eq!(l.points[1], LanePoint { tick: 299, value: -6.0 });
        assert_eq!(l.move_point(299, 0, -6.0), Some(101));
        assert_eq!(l.move_point(100, 0, 0.0), Some(0));
        assert_eq!(l.move_point(5, 50, 0.0), None, "no point there");
    }

    #[test]
    fn deleting_finds_its_point() {
        let mut l = lane("mix/level", &[(100, 0.0)]);
        assert!(!l.delete_point(99));
        assert!(l.delete_point(100));
        assert!(l.points.is_empty());
    }

    #[test]
    fn a_lane_for_an_unknown_setting_is_a_problem_and_says_which() {
        assert_eq!(
            lane("synth/from.the.future", &[]).problem(),
            Some(SongProblem::UnknownLaneSetting("synth/from.the.future".to_string()))
        );
        assert!(lane("mix/level", &[(5, 0.0), (5, 0.0)]).problem().is_some());
        assert!(lane("mix/level", &[(5, f32::NAN)]).problem().is_some());
        assert_eq!(lane("mix/level", &[(5, 0.0)]).problem(), None);
    }

    #[test]
    fn every_setting_can_have_a_lane() {
        for def in &PARAMS {
            let mut l = lane(def.id, &[]);
            l.add_point(0, def.min);
            l.add_point(100, def.max);
            assert_eq!(l.problem(), None, "{}", def.id);
            let reached = l.value_at(100).unwrap();
            assert!((reached - def.max).abs() <= (def.max - def.min) * 1e-4, "{}: {reached}", def.id);
        }
    }
}
