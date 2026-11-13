//! The d20 check: roll, add bonuses, meet a target.
//!
//! A natural 20 always succeeds and a natural 1 always fails, whatever the
//! bonuses are.

/// Whether a d20 `roll` whose bonuses add up to `total` meets `target`.
pub fn succeeds(roll: u32, total: i32, target: i32) -> bool {
    roll == 20 || (roll != 1 && total >= target)
}

/// Chance that d20 + `bonus` meets `target`.
pub fn success_chance(target: i32, bonus: i32) -> f32 {
    let need = (target - bonus).clamp(2, 20);
    (21 - need) as f32 / 20.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odds() {
        assert_eq!(success_chance(11, 0), 0.5);
        assert_eq!(success_chance(30, 0), 0.05); // only a natural 20
        assert_eq!(success_chance(1, 0), 0.95); // a natural 1 still fails
    }

    #[test]
    fn odds_match_the_rule() {
        for target in -5..40 {
            for bonus in -5..10 {
                let wins = (1..=20)
                    .filter(|roll| succeeds(*roll, *roll as i32 + bonus, target))
                    .count();
                assert_eq!(success_chance(target, bonus), wins as f32 / 20.0);
            }
        }
    }
}
