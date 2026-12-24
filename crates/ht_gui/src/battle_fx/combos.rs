//! Draw the resources spent on an attack. All motion uses the clip clock,
//! including the pause on the first hit that gets through.
use super::*;
use ht_battle::Twist;
use std::f32::consts::PI;

impl Canvas<'_> {
    /// Stagger the files horizontally and give each its own flight path.
    /// They converge on the first contact, even if a shield catches it.
    pub(super) fn appeal(&mut self, from: Vec2, to: Vec2, progress: f32, files: i32) {
        let arc = (PI * progress).sin();
        for index in 0..files {
            let k = index as f32 - (files - 1) as f32 * 0.5;
            let p = from.lerp(to, progress) + Vec2::new(32. * k, 43. + 8. * k) * arc;
            let slope = (progress * 5. + k).sin() * 0.45;
            self.document(p, slope);
        }
    }

    fn document(&mut self, p: Vec2, slope: f32) {
        for y in -12i32..=12 {
            let a = p + Vec2::new(y as f32 * slope - 9., y as f32);
            let fold = (-7 - y).max(0);
            self.rect(a, 19 - fold, 1, OUTLINE);
            if y.abs() <= 10 {
                self.rect(a + Vec2::X * 2., 15 - fold, 1, PAPER);
                if fold > 0 {
                    self.rect(a + Vec2::X * 12., 5 - fold, 1, GOLD);
                }
                if matches!(y, -6 | -3 | 0) {
                    self.rect(a + Vec2::X * 4., if y == 0 { 7 } else { 11 }, 1, OUTLINE);
                }
            }
        }
        let seal = p + Vec2::new(3. + 6. * slope, 6.);
        self.rect(seal - Vec2::splat(3.), 6, 6, RED);
        self.rect(seal - Vec2::ONE, 2, 2, PAPER);
    }

    /// The stack lands low on the opponent. Keep their face and HP clear.
    pub(super) fn avalanche(&mut self, at: Vec2, ground: f32, files: i32, age: f32) {
        if !(0.0..0.46).contains(&age) {
            return;
        }
        let fade = ((0.46 - age) / 0.10).clamp(0., 1.);
        let floor = Vec2::new(at.x, ground - 3.);
        let count = files * 3;
        for i in 0..count {
            let t = ((age - i as f32 * 0.014) / 0.13).clamp(0., 1.);
            if t == 0. {
                continue;
            }
            let end = floor + Vec2::new(((i * 13) % 17 - 8) as f32, -5. * i as f32);
            let p = at.lerp(end, t * t);
            let w = ((51 + i % 3 * 6) as f32 * fade) as i32;
            let a = p - Vec2::new((w / 2) as f32, 6.);
            self.rect(a, w, 7, OUTLINE);
            self.rect(a + Vec2::ONE, w - 2, 4, PAPER);
            self.rect(a + Vec2::new(2., 3.), w - 5, 1, [193, 139, 130, 255]);
            if w > 18 {
                self.rect(
                    a + Vec2::new(if i % 2 == 0 { 4. } else { (w - 14) as f32 }, -2.),
                    10,
                    5,
                    if i % 2 == 0 { PINK } else { GOLD },
                );
            }
        }
        // Loose sheets flutter out ahead of the collapsing stack.
        for i in 0..files + 1 {
            let t = (age - 0.025 * i as f32) / 0.34;
            if !(0.0..1.).contains(&t) {
                continue;
            }
            let end = floor + Vec2::new(-43. - i as f32 * 23., -9.);
            let p = at.lerp(end, t) - Vec2::Y * ((PI * t).sin() * (27. + i as f32 * 6.));
            if t < 0.85 {
                self.document(p, (t * 10. + i as f32).sin() * 0.6);
            } else {
                self.rect(p - Vec2::X * 8., 17, 3, PAPER);
            }
        }
    }

    /// Draw a tapered lightning trail following each cup's own arc.
    pub(super) fn caffeine_trail(&mut self, from: Vec2, to: Vec2, arc: f32, progress: f32) {
        let path = |u: f32| from.lerp(to, u) + Vec2::Y * (arc * (PI * u).sin());
        for lane in [-1., 0., 1.] {
            for j in (0..96).rev() {
                let t = j as f32 / 96.;
                let u = progress - t * if lane == 0. { 0.53 } else { 0.32 };
                if u < 0. {
                    continue;
                }
                let zig = [0., 1., 2., -2., -1., 0.][j / 4 % 6];
                let p = path(u) + Vec2::Y * (lane * (6. + t * 9.) + zig);
                let radius = ((1. - t) * if lane == 0. { 4. } else { 2. }).ceil() as i32;
                let ink = if lane == 0. { [246, 94, 31, 255] } else { GOLD };
                self.rect(p - Vec2::Y * radius as f32, 3, 2 * radius, ink);
                if t < 0.78 {
                    self.rect(p - Vec2::Y, 3, 2, PAPER);
                }
            }
        }
    }

    pub(super) fn splash(&mut self, at: Vec2, age: f32, second: bool) {
        let t = age / 0.21;
        if !(0.0..1.).contains(&t) {
            return;
        }
        for i in 0..9 {
            let angle = (i as f32 - 4.) * 0.33 + if second { 0.26 } else { -0.26 };
            let v = -Vec2::from_angle(angle) * (37. + 9. * (i % 3) as f32);
            let p = at + v * (0.15 + 0.85 * t) + Vec2::Y * (25. * t * t);
            let w = ((1. - t) * 5.).ceil() as i32;
            self.rect(p, w + 2, w + 2, [114, 43, 26, 255]);
            self.rect(p + Vec2::ONE, w, w, GOLD);
            self.rect(p + Vec2::ONE, 2, 1, PAPER);
        }
    }

    pub(super) fn rally(&mut self, p: Vec2, allies: i32, progress: f32) {
        // One voice per classmate. The second wave stays behind the first.
        for i in 0..allies {
            let r = 7. + 12. * (PI * progress).sin() + 4. * i as f32;
            let origin = p - Vec2::X * (19. + r + i as f32 * 14.);
            for j in -28..=28 {
                let dir = Vec2::from_angle(j as f32 * 0.04);
                self.rect(origin + dir * r, 4, 3, GREEN);
                self.rect(origin + dir * (r + 3.), 2, 2, PAPER);
            }
        }
    }

    pub(super) fn classmates(&mut self, count: i32, ground: f32, active: Option<&Clip>) {
        for i in 0..count {
            let mut foot = Vec2::new(42. - 27. * i as f32, ground - 3. - i as f32 * 7.);
            let mut cheer = 0.;
            if let Some(clip) = active.filter(|c| c.play.side == Side::Player) {
                let p = &clip.play;
                if p.card.twist == Twist::Recruit && i >= p.before.player_state.allies {
                    let t = ((clip.elapsed - CONTACT) / 0.20).clamp(0., 1.);
                    foot.x -= 62. * (1. - t).powi(2);
                    cheer = (t * PI).sin();
                } else if p.card.twist == Twist::Rally && p.result.bonus_damage > 0 {
                    let t = ((clip.elapsed - i as f32 * 0.04) / 0.50).clamp(0., 1.);
                    cheer = (t * PI).sin();
                }
            }
            self.rect(foot - Vec2::new(14., 2.), 29, 4, [24, 15, 44, 178]);
            self.classmate(foot - Vec2::Y * (cheer * 7.).round(), i == 1, cheer);
        }
    }

    fn classmate(&mut self, foot: Vec2, second: bool, cheer: f32) {
        let coat = if second {
            [243, 82, 73, 255]
        } else {
            [33, 187, 179, 255]
        };
        let skin = if second {
            [170, 95, 70, 255]
        } else {
            [255, 190, 133, 255]
        };
        let hat = if second { GOLD } else { [110, 63, 139, 255] };
        let shade = if second {
            [158, 44, 71, 255]
        } else {
            [27, 98, 125, 255]
        };
        let highlight = if second {
            [255, 158, 100, 255]
        } else {
            [94, 252, 205, 255]
        };
        let mut sprite = |origin: Vec2, rows: &[&str]| {
            for (y, row) in rows.iter().enumerate() {
                for (x, pixel) in row.bytes().enumerate() {
                    let color = match pixel {
                        b'#' => OUTLINE,
                        b'c' => coat,
                        b'v' => shade,
                        b'l' => highlight,
                        b'g' => GOLD,
                        b'h' => hat,
                        b's' => skin,
                        b'w' => PAPER,
                        b'+' => GREEN,
                        b'd' => [66, 59, 104, 255],
                        _ => continue,
                    };
                    self.rect(origin + Vec2::new(x as f32, y as f32) * 2., 2, 2, color);
                }
            }
        };
        let body = foot - Vec2::new(14., 30.);
        sprite(
            body,
            &[
                "...###sss###..",
                "..#vlc#w#lc#..",
                ".#d#vc#w#cc##.",
                "#dd#vc#w#ccvs#",
                "#hd#vc#w#cv##.",
                "#hd#vs#w#cv#..",
                ".###vv#w#vv#..",
                "...#########..",
                "...#dwd#dw#...",
                "...#dd##dd#...",
                "..#dd#.#dd#...",
                "..#dd#..#dd#..",
                "..#ww#..#ww#..",
                ".#ccww#.#ccww#",
                ".######.######",
            ],
        );
        let head = body - Vec2::Y * 22.;
        if second {
            sprite(
                head,
                &[
                    "......####....",
                    "....##hhhh##..",
                    "...#hhhhwhhh#.",
                    "...#hhhhhhhhh#",
                    "..#ggggwggggg#",
                    "..##ssssssss#.",
                    "...#s########.",
                    "...#s#wg##wg#.",
                    "...#s####s###.",
                    "....#sssssws#.",
                    ".....#######..",
                ],
            );
        } else {
            sprite(
                head,
                &[
                    "..###.........",
                    ".#hhh######...",
                    ".#hh#hhhhhh#..",
                    "..##hhwwhhhh#.",
                    "..#hhhhh#h###.",
                    ".#hhhhh#ssss#.",
                    ".#hhh#sss#ss#.",
                    ".#hhh#sss#sss#",
                    ".#hh#sssssss#.",
                    "..##.#ssssw#..",
                    "......#####...",
                ],
            );
        }
        if cheer > 0.2 {
            let sign = head + Vec2::new(3., -23. - 4. * cheer);
            sprite(
                sign,
                &[
                    "###########",
                    "#+++++++++#",
                    "#++++#++++#",
                    "#++++#++++#",
                    "#++++#++++#",
                    "#+++++++++#",
                    "#++++#++++#",
                    "#+++++++++#",
                    "###########",
                    ".....#+#...",
                    ".....##....",
                ],
            );
            // Raised fist on the backpack side, clear of the face.
            sprite(
                body - Vec2::new(1., 10.),
                &[
                    ".###.", "#sss#", "#ss#.", ".##..", ".#l#.", ".#c#.", ".#v#.", "..##.",
                ],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_battle::{Card, Fight};

    fn play(f: &mut Fight, card: Card) -> Clip {
        Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play: f.play_recorded(Side::Player, card).unwrap(),
            elapsed: 0.,
        }
    }

    fn fight() -> Fight {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        f.prepare_round(&mut rng);
        f
    }

    fn ink_count(clip: &Clip, color: Ink) -> usize {
        let mut image = vec![0; WIDTH as usize * 260 * 4];
        Canvas(&mut image).action(
            clip,
            [Vec2::new(130., 110.), Vec2::new(350., 110.)],
            "",
            190.,
        );
        image
            .chunks_exact(4)
            .filter(|pixel| **pixel == color)
            .count()
    }

    #[test]
    fn folders_land_only_on_a_successful_appeal_then_clear() {
        let mut card = Card::new(Attack, 2);
        card.twist = Twist::Appeal;
        for (files, block) in [(0, 0), (3, 10), (2, 1)] {
            let mut f = fight();
            f.player_state.files = files;
            f.enemy_state.shield = block;
            let mut clip = play(&mut f, card);
            clip.elapsed = CONTACT + 0.30;
            assert_eq!(ink_count(&clip, PINK) > 0, files == 2);
            clip.elapsed = CONTACT + 0.48;
            assert_eq!(ink_count(&clip, PINK), 0);
        }
    }

    #[test]
    fn espresso_trails_follow_both_contacts_but_never_invent_a_second_hit() {
        let card = Card::new(DoubleStrike, 1);
        for resolve in [1, 20] {
            let mut f = fight();
            f.resolve = resolve;
            f.player_state.caffeinated = true;
            let mut clip = play(&mut f, card);
            let orange = [246, 94, 31, 255];
            clip.elapsed = CONTACT - 0.05;
            assert!(ink_count(&clip, orange) > 0);
            clip.elapsed += SECOND;
            assert_eq!(ink_count(&clip, orange) > 0, resolve > 1);
        }
    }

    #[test]
    fn recruits_enter_on_contact_and_capped_recruits_do_not_repeat_the_entrance() {
        let mut f = fight();
        let mut card = Card::new(PowerTrip, 1);
        card.twist = Twist::Recruit;
        let render = |clip: &Clip, reduced| {
            let mut image = vec![0; WIDTH as usize * 200 * 4];
            Canvas(&mut image).classmates(
                clip.frame().player_state.allies,
                180.,
                if reduced { None } else { Some(clip) },
            );
            image
        };
        for i in 0..3 {
            let mut clip = play(&mut f, card);
            let before = render(&clip, false);
            clip.elapsed = CONTACT + 0.10;
            assert_eq!(before == render(&clip, false), i == 2);
            let still = render(&clip, true);
            clip.elapsed = CONTACT + 0.21;
            assert!(still == render(&clip, false));
        }
    }
}
