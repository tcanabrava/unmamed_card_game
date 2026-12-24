//! The opponent's projectile becomes the seal above the result.
use super::*;
use crate::battle_ending::Ending;
use ht_battle_view::Stage;
use std::f32::consts::PI;

impl Canvas<'_> {
    pub(super) fn verdict(&mut self, stage: &Stage, scale: f32, ending: &Ending, still: bool) {
        let Some(winner) = ending.winner() else {
            return;
        };
        let won = winner == Side::Player;
        let ink = if won { GOLD } else { RED };
        let height = stage.actor_height(1.);
        let ground = stage.size.y - stage.ground_offset();
        let target = Vec2::new(stage.size.x * 0.5, ground - height * 0.93) * scale;
        let t = if still { 1. } else { ending.entrance() };
        let start = stage.casting_points()[1] * scale;
        let pos = start.lerp(target, t) - Vec2::Y * ((PI * t).sin() * height * scale * 0.26);
        if t >= 1. {
            let age = ending.age - crate::battle_ending::STAMP;
            if !still {
                self.rays(target, age, ink);
                self.scraps(target, age, won);
            }
            // A stepped, double-lined seal with a solid centre. Its silhouette
            // keeps small props (keys, red tape) readable over lit windows.
            for y in -20i32..=20 {
                let w = 20.min(29 - y.abs());
                let p = target + Vec2::new(-w as f32, y as f32);
                self.rect(p, 2 * w + 1, 1, OUTLINE);
                if y.abs() <= 18 {
                    self.rect(p + Vec2::X * 2., 2 * w - 3, 1, ink);
                }
                if y.abs() <= 16 {
                    self.rect(p + Vec2::X * 4., 2 * w - 7, 1, OUTLINE);
                }
            }
            for side in [-1., 1.] {
                for i in 0..3 {
                    let len = 19 - i * 5;
                    let shift = if side < 0. { len as f32 } else { 0. };
                    let at = target + Vec2::new(side * 23. - shift, -6. + i as f32 * 5.);
                    self.rect(at + Vec2::Y, len, 4, OUTLINE);
                    self.rect(at, len, 3, ink);
                }
            }
        }
        // The supervisor throws the same book as the professor in combat.
        // On the result, the long-awaited email finally arrives.
        if stage.opponent.ends_with("/thesis_supervisor.png") {
            self.prop(
                pos,
                &[
                    "#############",
                    "#WWWWWWWWWWW#",
                    "#W#WWWWWWW#W#",
                    "#WW#WWWWW#WW#",
                    "#WWW#WWW#WWW#",
                    "#WWWW###WWWW#",
                    "#WWWWRRRWWWW#",
                    "#WWWWWRWWWWW#",
                    "#############",
                ],
            );
        } else {
            self.strike(pos, &stage.opponent);
        }
    }

    fn scraps(&mut self, origin: Vec2, age: f32, won: bool) {
        for i in 0..56 {
            let t = age - (i % 7) as f32 * 0.046;
            if !(0.0..1.55).contains(&t) {
                continue;
            }
            let side = if i % 2 == 0 { 1. } else { -1. };
            let drift = (t * 10. + i as f32).sin();
            let speed = 80. + ((i * 13) % 80) as f32;
            let mut ink = if won {
                [PAPER, GOLD, GREEN, BLUE][i % 4]
            } else {
                [RED, [255, 143, 92, 255], OUTLINE][i % 3]
            };
            ink[3] = (255. * ((1.55 - t) * 2.).min(1.)) as u8;
            let x = side * (21. + speed * t) + drift * 5.;
            let y = if won {
                137. * t * t - (65. + (i % 5) as f32 * 31.) * t
            } else {
                // Rejected papers drop in two streaks down the sides.
                135. * t * t - 36. * t - (i % 6) as f32 * 6.
            };
            self.rect(
                origin + Vec2::new(x, y),
                1 + (3. * drift.abs()) as i32,
                if won { 2 } else { 5 },
                ink,
            );
        }
    }
}
