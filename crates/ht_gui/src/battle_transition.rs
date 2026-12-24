//! Present a change of scene without advancing the campaign or rolling dice.
use bevy::prelude::*;
use ht_battle_view::StageWipe;

const CLOSE: f32 = 0.21;
const OPEN: f32 = 0.34;

#[derive(Default)]
pub(crate) struct Transition {
    initialized: bool,
    pub showing: Option<String>,
    age: Option<f32>,
}

impl Transition {
    pub fn active(&self) -> bool {
        self.age.is_some()
    }

    pub fn covering(&self) -> bool {
        self.age.is_some_and(|age| age < CLOSE)
    }

    /// The verdict closes after the stage system has run. Reserve the next
    /// input frame immediately so a dismissal cannot also choose a map action.
    pub fn leave(&mut self) {
        if self.showing.is_some() {
            self.age = Some(0.);
        }
    }

    pub fn advance(&mut self, target: Option<&str>, dt: f32, instant: bool, skip: bool) {
        let changed = self.showing.as_deref() != target;
        if !self.initialized || instant || (skip && self.active()) {
            self.initialized = true;
            self.age = None;
            if changed {
                self.showing = target.map(str::to_owned);
            }
            return;
        }
        if changed && !self.active() {
            self.age = Some(0.);
            return;
        }
        let Some(age) = &mut self.age else { return };
        // Always paint at least one fully closed frame, including after a stall.
        if *age < CLOSE {
            *age = (*age + dt).min(CLOSE);
            if *age == CLOSE {
                self.showing = target.map(str::to_owned);
            }
        } else {
            *age += dt;
            if *age >= CLOSE + OPEN {
                self.age = None;
            }
        }
    }

    pub fn wipe(&self, top: f32, width: f32) -> StageWipe {
        let Some(age) = self.age else {
            return StageWipe::default();
        };
        let reveal = ((age - CLOSE) / OPEN).clamp(0., 1.);
        let t = (age / CLOSE).min(1.).min(1. - reveal);
        let cover = t * t * (3. - 2. * t);
        let entry_offset = if age >= CLOSE && self.showing.is_some() {
            // The ink uncovers the centre first. Land on the ground line
            // just before the controls become interactive.
            width * 0.19 * (1. - reveal * reveal).powi(2)
        } else {
            0.
        };
        StageWipe {
            cover,
            entry_offset,
            top,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_only_under_full_cover_and_keep_the_hand_until_then() {
        let mut cut = Transition::default();
        let enemy = Some("police");
        cut.advance(None, 0., false, false);
        cut.advance(enemy, 0., false, true); // Enter used to travel
        assert!(cut.covering());
        cut.advance(enemy, CLOSE * 0.5, false, false);
        assert!(cut.showing.is_none());
        assert_eq!(cut.wipe(96., 960.).cover, 0.5);
        cut.advance(enemy, 1., false, false);
        assert_eq!(cut.showing.as_deref(), enemy);
        assert!(!cut.covering());
        let closed = cut.wipe(96., 960.);
        assert_eq!(closed.cover, 1.);
        assert!(closed.entry_offset > 0.);
        cut.advance(enemy, OPEN * 0.5, false, false);
        assert!(cut.wipe(96., 960.).entry_offset < closed.entry_offset);
        cut.advance(enemy, OPEN, false, false);
        assert!(!cut.active());
        cut.leave();
        assert!(cut.covering());
        cut.advance(None, CLOSE, false, false);
        assert!(cut.showing.is_none());
        assert_eq!(cut.wipe(96., 960.).cover, 1.);
        cut.advance(None, OPEN, false, false);
        assert!(!cut.active());
    }

    #[test]
    fn resume_skip_and_reduced_motion_never_leave_a_curtain() {
        let mut cut = Transition::default();
        cut.advance(Some("landlord"), 0., false, false);
        assert!(!cut.active());
        cut.leave();
        cut.advance(None, 0., false, true);
        assert!(!cut.active());
        assert!(cut.showing.is_none());
        cut.advance(Some("police"), 0., false, false);
        assert!(cut.active());
        cut.advance(Some("police"), 0., true, false);
        assert_eq!(cut.showing.as_deref(), Some("police"));
        assert_eq!(cut.wipe(96., 960.).cover, 0.);
        assert!(!cut.active());
    }
}
