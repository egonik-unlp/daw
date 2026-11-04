//! Undo and redo. Each step is a whole song, but tracks are shared between steps until they change,
//! so a step costs little. History lasts for the session.

use std::sync::Arc;

use crate::song::Song;

#[derive(Default)]
pub struct History {
    undo: Vec<Arc<Song>>,
    redo: Vec<Arc<Song>>,
    gesture: Option<GestureState>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GestureState {
    NoEditYet,
    Recorded,
}

impl History {
    /// Everything edited until [`History::end_gesture`] is one step, such as one whole drag.
    pub fn begin_gesture(&mut self) {
        self.gesture = Some(GestureState::NoEditYet);
    }

    pub fn end_gesture(&mut self) {
        self.gesture = None;
    }

    /// Call with the song as it stands, just before changing it.
    pub fn before_edit(&mut self, current: &Arc<Song>) {
        match self.gesture {
            Some(GestureState::Recorded) => {}
            Some(GestureState::NoEditYet) => {
                self.undo.push(current.clone());
                self.gesture = Some(GestureState::Recorded);
            }
            None => self.undo.push(current.clone()),
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The song to go back to, if there is one. Ends any gesture in progress.
    pub fn undo(&mut self, current: &Arc<Song>) -> Option<Arc<Song>> {
        self.gesture = None;
        let previous = self.undo.pop()?;
        self.redo.push(current.clone());
        Some(previous)
    }

    /// The song to go forward to, if there is one. Ends any gesture in progress.
    pub fn redo(&mut self, current: &Arc<Song>) -> Option<Arc<Song>> {
        self.gesture = None;
        let next = self.redo.pop()?;
        self.undo.push(current.clone());
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Tempo;

    /// A song recognisable by its tempo.
    fn version(bpm: f64) -> Arc<Song> {
        Arc::new(Song { tempo: Tempo::from_bpm(bpm), ..Song::default() })
    }

    fn bpm(song: &Arc<Song>) -> f64 {
        song.tempo.bpm()
    }

    #[test]
    fn undo_and_redo_walk_back_and_forth() {
        let mut h = History::default();
        let (a, b, c) = (version(100.0), version(110.0), version(120.0));
        h.before_edit(&a);
        h.before_edit(&b);
        let back = h.undo(&c).unwrap();
        assert_eq!(bpm(&back), 110.0);
        let back = h.undo(&back).unwrap();
        assert_eq!(bpm(&back), 100.0);
        assert!(h.undo(&back).is_none());
        let forward = h.redo(&back).unwrap();
        assert_eq!(bpm(&forward), 110.0);
        let forward = h.redo(&forward).unwrap();
        assert_eq!(bpm(&forward), 120.0);
        assert!(h.redo(&forward).is_none());
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let mut h = History::default();
        h.before_edit(&version(100.0));
        h.undo(&version(110.0)).unwrap();
        assert!(h.can_redo());
        h.before_edit(&version(100.0));
        assert!(!h.can_redo());
    }

    #[test]
    fn a_whole_drag_is_one_step() {
        let mut h = History::default();
        h.begin_gesture();
        h.before_edit(&version(100.0));
        h.before_edit(&version(101.0));
        h.before_edit(&version(102.0));
        h.end_gesture();
        let back = h.undo(&version(103.0)).unwrap();
        assert_eq!(bpm(&back), 100.0, "all the way to before the drag");
        assert!(!h.can_undo());
    }

    #[test]
    fn a_gesture_with_no_edit_adds_no_step() {
        let mut h = History::default();
        h.begin_gesture();
        h.end_gesture();
        assert!(!h.can_undo());
    }

    #[test]
    fn edits_after_a_gesture_are_steps_of_their_own() {
        let mut h = History::default();
        h.begin_gesture();
        h.before_edit(&version(100.0));
        h.end_gesture();
        h.before_edit(&version(101.0));
        assert_eq!(bpm(&h.undo(&version(102.0)).unwrap()), 101.0);
    }

    #[test]
    fn undo_during_a_gesture_ends_it() {
        let mut h = History::default();
        h.begin_gesture();
        h.before_edit(&version(100.0));
        h.undo(&version(101.0)).unwrap();
        h.before_edit(&version(100.0));
        h.before_edit(&version(105.0));
        assert_eq!(bpm(&h.undo(&version(106.0)).unwrap()), 105.0, "separate steps again");
    }
}
