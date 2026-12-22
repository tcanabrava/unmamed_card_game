//! Low composure follows the displayed HP, including the gap between two hits.
use crate::{battle_feedback::BattlePlayback, battle_options::BattleOptions};
use bevy::prelude::*;
use ht_battle_view::{BattleDialog, ReducedMotion};

pub(crate) fn critical([student, enemy]: [f32; 2]) -> bool {
    student > 0. && student <= 0.25 && enemy > 0.
}

#[derive(Resource, Default)]
pub(crate) struct CriticalHealth {
    remaining: f32,
    phase: f32,
    beats_left: u8,
    pub beat: bool,
    pub quiet: bool,
    pub pulse: f32,
}

impl CriticalHealth {
    pub fn active(&self) -> bool {
        self.remaining > 0.
    }

    fn advance(&mut self, meters: Option<[f32; 2]>, dt: f32, quiet: bool, still: bool) {
        let Some([hp, _]) = meters.filter(|&hp| critical(hp)) else {
            *self = Self::default();
            return;
        };
        // One short warning on entry or further damage. Never loop while the
        // player considers their hand. Leave the attack and its sound clear.
        if !self.active() || hp < self.remaining {
            self.beats_left = 3;
            self.phase = -0.22;
        }
        self.remaining = hp;
        self.quiet = quiet;
        self.beat = false;
        self.pulse = 0.;
        if quiet {
            return;
        }
        let period = 0.72 + hp;
        let old = self.phase;
        self.phase += dt;
        if old < 0. && self.phase >= 0. || self.phase >= period {
            // A stalled frame must not queue a backlog of beats.
            self.phase %= period;
            if self.beats_left > 0 {
                self.beats_left -= 1;
                self.beat = true;
            }
        }
        if !still && self.phase >= 0. {
            // The two peaks in the heartbeat recording are 210 ms apart.
            let bump = |at: f32| (1. - ((self.phase - at) / 0.12).abs()).max(0.).powi(2);
            self.pulse = bump(0.06) + 0.62 * bump(0.27);
        }
    }
}

pub(crate) fn update(
    mut health: ResMut<CriticalHealth>,
    dialog: Res<BattleDialog>,
    playback: Res<BattlePlayback>,
    options: Res<BattleOptions>,
    reduced: Res<ReducedMotion>,
    time: Res<Time>,
) {
    // Meters always show resolved HP. Projected damage belongs to the stripes.
    let meters = dialog.0.as_ref().and_then(|d| d.meters);
    health.advance(
        meters,
        time.delta_secs(),
        options.open || playback.busy(),
        reduced.0,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_living_student_in_an_unfinished_fight_can_be_critical() {
        assert!(critical([3. / 12., 1.]));
        assert!(critical([1. / 12., 0.1]));
        assert!(!critical([4. / 12., 0.1]));
        assert!(!critical([0., 1.]));
        assert!(!critical([0.1, 0.]));
    }

    #[test]
    fn warn_three_times_then_only_rearm_on_further_damage() {
        let mut h = CriticalHealth::default();
        let low = Some([0.25, 1.]);
        let mut count = 0;
        for _ in 0..600 {
            h.advance(low, 1. / 60., false, false);
            count += usize::from(h.beat);
        }
        assert_eq!(count, 3);
        h.advance(Some([0.25, 0.6]), 1., false, false);
        assert!(!h.beat);
        h.advance(Some([0.1, 0.6]), 0.24, false, false);
        assert!(h.beat);
        h.advance(None, 0., false, false);
        assert!(!h.active() && !h.beat && h.pulse == 0.);
        h.advance(Some([1., 1.]), 1., false, false);
        assert!(!h.active());
    }

    #[test]
    fn card_reading_and_pauses_hold_the_warning_and_reduced_motion_stays_still() {
        let mut h = CriticalHealth::default();
        let low = Some([0.2, 1.]);
        h.advance(low, 20., true, false);
        assert!(h.active() && h.quiet && !h.beat);
        h.advance(low, 0.28, false, false);
        assert!(h.beat && h.pulse > 0.9);
        h.advance(low, 12., true, false);
        assert!(!h.beat && h.pulse == 0.);
        h.advance(low, 0.92, false, true);
        assert!(h.beat && h.pulse == 0.);
        h.advance(Some([0., 1.]), 1., false, false);
        assert!(!h.active() && !h.beat);
    }
}
