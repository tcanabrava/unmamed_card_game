//! Pixel effects live on a transparent, nearest-filtered plane over the combatants.
//! All positions are in stage coordinates. No animation touches gameplay RNG.
use crate::battle_feedback::{BattlePlayback, CONTACT, Clip, Finisher, SECOND};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use ht_battle::{CardKind::*, Side};
use ht_battle_view::{BattleView, ReducedMotion};

mod combos;
mod verdict;

#[derive(Component)]
pub(crate) struct Overlay;

const WIDTH: i32 = 480;
type Ink = [u8; 4];
const OUTLINE: Ink = [35, 15, 43, 255];
const PAPER: Ink = [255, 243, 202, 255];
const RED: Ink = [243, 68, 65, 255];
const GOLD: Ink = [255, 195, 53, 255];
const BLUE: Ink = [75, 222, 255, 255];
const PINK: Ink = [255, 98, 172, 255];
const GREEN: Ink = [81, 237, 157, 255];

pub(crate) fn release_time(kind: ht_battle::CardKind) -> f32 {
    if kind == CashIn { 0.13 } else { 0.095 }
}

struct Canvas<'a>(&'a mut [u8]);
impl Canvas<'_> {
    /// Shade just the edges of the arena, behind all text and card artwork.
    fn vignette(&mut self, pulse: f32) {
        let width = WIDTH as usize;
        let height = self.0.len() / (4 * width);
        for (y, row) in self.0.chunks_exact_mut(4 * width).enumerate() {
            let vertical = (2. * y as f32 / height as f32 - 1.).abs();
            let span = 42. + 48. * vertical.powi(3) + 7. * pulse;
            for x in 0..span as usize {
                // Dither the boundary between steps on the native pixel grid.
                let dither = ((x + y) % 2) as f32 * 0.06;
                let falloff = ((1. - x as f32 / span + dither) * 8.).floor() / 8.;
                let alpha = (falloff.powi(2) * (168. + 46. * pulse)) as u8;
                let pixel = [137, 13, 46, alpha];
                for i in [x, width - x - 1] {
                    row[i * 4..i * 4 + 4].copy_from_slice(&pixel);
                }
            }
        }
    }

    fn rect(&mut self, p: Vec2, w: i32, h: i32, c: Ink) {
        let x = p.x.round() as i32;
        let y = p.y.round() as i32;
        for row in y.max(0)..(y + h).min(self.0.len() as i32 / (4 * WIDTH)) {
            for col in x.max(0)..(x + w).min(WIDTH) {
                let i = ((row * WIDTH + col) * 4) as usize;
                self.0[i..i + 4].copy_from_slice(&c);
            }
        }
    }
    fn ring(&mut self, p: Vec2, r: f32, c: Ink) {
        for i in 0..96 {
            let at = p + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 96.) * r;
            self.rect(at, 2, 2, c);
        }
    }
    fn receipt(&mut self, p: Vec2, c: Ink) {
        let a = p - Vec2::new(8., 11.);
        self.rect(a, 17, 23, OUTLINE);
        self.rect(a + Vec2::ONE, 15, 21, c);
        self.rect(a + Vec2::splat(3.), 11, 17, PAPER);
        for i in 0..3 {
            self.rect(a + Vec2::new(4., 5. + 3. * i as f32), 9 - i, 1, OUTLINE);
        }
        self.rect(a + Vec2::new(8., 14.), 5, 4, RED);
    }
    // A dotted receipt is a preview. Its border fills when the card resolves.
    fn pending_guard(&mut self, p: Vec2) {
        let a = p - Vec2::new(8., 11.);
        self.rect(a, 17, 23, [16, 63, 107, 210]);
        for x in [0., 15.] {
            for y in (0..22).step_by(5) {
                self.rect(a + Vec2::new(x, y as f32), 2, 3, BLUE);
            }
        }
        for y in [0., 21.] {
            for x in (0..15).step_by(5) {
                self.rect(a + Vec2::new(x as f32, y), 3, 2, BLUE);
            }
        }
        self.rect(p - Vec2::new(4., 1.), 9, 3, BLUE);
        self.rect(p - Vec2::new(1., 4.), 3, 9, BLUE);
    }

    fn stamp(&mut self, p: Vec2, r: f32) {
        self.ring(p, r + 1., OUTLINE);
        self.ring(p, r - 1., OUTLINE);
        self.ring(p, r, PINK);
        let half = (r * 0.68) as i32;
        for i in -half..=half {
            self.rect(p + Vec2::new(i as f32, -(i as f32)), 3, 3, PINK);
        }
    }
    fn coin(&mut self, p: Vec2) {
        for i in -10i32..=10 {
            let w = (100. - (i * i) as f32).sqrt() as i32;
            self.rect(p + Vec2::new(-w as f32, i as f32), 2 * w + 1, 1, GOLD);
        }
        self.ring(p, 11., OUTLINE);
        self.ring(p, 9., PAPER);
        self.rect(p + Vec2::new(-4., -4.), 2, 9, OUTLINE);
        for i in [-5., 5.] {
            self.rect(p + Vec2::new(-3., i), 7, 2, OUTLINE);
        }
        for i in [-2., 1.] {
            self.rect(p + Vec2::new(-6., i), 9, 1, OUTLINE);
        }
    }
    fn seal(&mut self, p: Vec2) {
        self.rect(p + Vec2::new(-4., 2.), 3, 9, GREEN);
        self.rect(p + Vec2::new(2., 2.), 3, 9, GREEN);
        self.rect(p - Vec2::splat(5.), 11, 11, OUTLINE);
        self.ring(p, 6., GREEN);
        self.rect(p - Vec2::new(0., 3.), 2, 7, PAPER);
        self.rect(p - Vec2::new(3., 0.), 7, 2, PAPER);
    }
    fn burst(&mut self, p: Vec2, t: f32, color: Ink) {
        if !(0.0..1.0).contains(&t) {
            return;
        }
        let mut c = color;
        c[3] = ((1. - t * t) * 255.) as u8;
        if t < 0.5 {
            self.ring(p, 6. + 36. * t, c);
        }
        for i in 0..21 {
            let velocity = Vec2::from_angle(i as f32 * 2.4) * (22. + (i % 6) as f32 * 5.);
            let point = p + t * velocity + Vec2::Y * (24. * t * t - 16. * t);
            self.rect(
                point,
                2 + i % 3,
                2,
                if i % 3 == 0 { [255, 247, 205, c[3]] } else { c },
            );
        }
    }
    // Leave the centre open so the hit pose and damage number remain readable.
    fn rays(&mut self, p: Vec2, age: f32, ink: Ink) {
        let t = age / 0.32;
        if !(0.0..1.0).contains(&t) {
            return;
        }
        let alpha = (255. * (1. - t * t)) as u8;
        for i in 0..12 {
            let dir = Vec2::from_angle((i as f32 + 0.25) * std::f32::consts::TAU / 12.);
            let end = 24. + 25. * t.sqrt() + 10. * (i % 2) as f32;
            let len = (end - 10.) * (1. - t);
            let mut color = if i % 2 == 0 { ink } else { GOLD };
            color[3] = alpha;
            for step in 0..len as i32 {
                let width = 1 + (step as f32 / len * 4.) as i32;
                let at = p + dir * (end - step as f32);
                self.rect(at - Vec2::splat(width as f32 * 0.5), width, width, color);
            }
            if i % 2 == 1 {
                let tip = p + dir * (end + 4.);
                let glint = [255, 249, 216, alpha];
                self.rect(tip - Vec2::Y * 3., 1, 7, glint);
                self.rect(tip - Vec2::X * 2., 5, 1, glint);
            }
        }
    }
    fn espresso(&mut self, p: Vec2, t: f32) {
        self.prop(
            p,
            &[
                "##########..",
                "#WBBBBBBW###",
                "#WWWWWWWW#W#",
                ".#WWWWWW#.#W",
                ".#WGGGGW###.",
                "..#WWWW#....",
                "###BBBB####.",
                ".#WWWWWWW#..",
                "..#######...",
            ],
        );
        for i in 0..3 {
            for j in 0..8 {
                let h = j as f32;
                let curl = (t * 26. + h * 0.6 + i as f32).sin() * 1.8;
                self.rect(
                    p + Vec2::new(-8. + i as f32 * 5. + curl, -11. - h),
                    2,
                    1,
                    PAPER,
                );
            }
        }
    }

    fn finisher(&mut self, at: Vec2, age: f32, kind: Finisher) {
        use Finisher::*;
        let t = age / 0.42;
        if !(0.0..1.0).contains(&t) {
            return;
        }
        let ink = match kind {
            Tax => GOLD,
            Coffee => PAPER,
            Enemy(_) | Paperwork => RED,
            Appeal => PINK,
            Rally => GREEN,
        };
        self.rays(at, age, ink);
        // Kick debris back into the open space between the fighters. The
        // opponent's face and the stack of damage numbers stay clear.
        for i in -1..=1 {
            let k = i as f32;
            let flight = (t * 1.3 - k.abs() * 0.12).max(0.);
            if !(0.04..1.).contains(&flight) {
                continue;
            }
            let p = at
                + Vec2::new(
                    -18. - (104. - 22. * k.abs()) * flight.sqrt(),
                    (k * 53. - 35.) * flight + 89. * flight * flight,
                );
            if flight > 0.82 && matches!(kind, Tax | Paperwork | Coffee) {
                let r = ((1. - flight) * 28.).ceil() as i32;
                self.rect(p - Vec2::X * r as f32, 2 * r, 1, ink);
                self.rect(p - Vec2::Y * r as f32, 1, 2 * r, PAPER);
                continue;
            }
            match kind {
                Tax => self.coin(p),
                Paperwork => self.receipt(p, RED),
                Enemy(_) | Appeal | Rally => return,
                Coffee => {
                    // A split coffee bean tumbling back from the splash.
                    let axis = Vec2::from_angle(flight * 8. + k);
                    for j in -7..=7 {
                        let u = j as f32;
                        let r = (49. - u * u).sqrt() * 0.68;
                        for x in -(r as i32)..=r as i32 {
                            let pt = p + axis * u + axis.perp() * x as f32;
                            let c = if x == (u * 0.45).sin().round() as i32 {
                                GOLD
                            } else if x.abs() == r as i32 {
                                OUTLINE
                            } else {
                                [167, 80, 45, 255]
                            };
                            self.rect(pt, 2, 2, c);
                        }
                    }
                }
            }
        }
    }

    fn prop(&mut self, p: Vec2, rows: &[&str]) {
        let origin = p - Vec2::new(rows[0].len() as f32, rows.len() as f32);
        for (y, row) in rows.iter().enumerate() {
            for (x, pixel) in row.bytes().enumerate() {
                let ink = match pixel {
                    b'#' => OUTLINE,
                    b'W' => PAPER,
                    b'G' => GOLD,
                    b'R' => RED,
                    b'S' => [167, 165, 202, 255],
                    b'V' => [150, 73, 229, 255],
                    b'B' => [187, 92, 29, 255],
                    _ => continue,
                };
                self.rect(origin + Vec2::new(x as f32, y as f32) * 2., 2, 2, ink);
            }
        }
    }
    fn strike(&mut self, p: Vec2, art: &str) {
        let a = p - Vec2::new(12., 8.);
        if art.ends_with("professor.png") || art.ends_with("supervisor.png") {
            self.rect(a, 25, 20, OUTLINE);
            self.rect(a + Vec2::ONE, 23, 18, [168, 42, 66, 255]);
            self.rect(a + Vec2::new(2., 14.), 22, 4, PAPER);
            self.rect(a + Vec2::new(3., 1.), 2, 13, GOLD);
            // The €45 memoir.
            for (y, row) in ["101 111", "101 100", "111 111", "001 001", "001 111"]
                .iter()
                .enumerate()
            {
                for (x, b) in row.bytes().enumerate() {
                    if b == b'1' {
                        self.rect(
                            a + Vec2::new(8. + x as f32 * 2., 3. + y as f32 * 2.),
                            2,
                            2,
                            GOLD,
                        );
                    }
                }
            }
        } else if art.ends_with("expensive_waiter.png") {
            self.prop(
                p,
                &[
                    "......###......",
                    "......#G#......",
                    "....#######....",
                    "...#SWWWSSV#...",
                    "..#SWWSSSSSV#..",
                    "..#WWSSSSSSV#..",
                    ".#SWSSSSSSSVV#.",
                    ".#SSSSSSSSSVV#.",
                    "###############",
                    ".#WWWWWWWWSSS#.",
                    "..###########..",
                ],
            );
        } else if art.ends_with("christmas_vendor.png") {
            self.prop(
                p,
                &[
                    "......#......",
                    ".....#B#.....",
                    ".....#G#.....",
                    "....#GWG#....",
                    "####BGWGB####",
                    "#BGWWGGGWWGB#",
                    ".#BGGGRGGGB#.",
                    "..#GWGGGWG#..",
                    "...#WGWGW#...",
                    "..#GWGBGWG#..",
                    "..#GB#.#BG#..",
                    "..#B#...#B#..",
                    "..##.....##..",
                ],
            );
        } else if art.ends_with("aggressive_drunk.png") {
            self.prop(
                p,
                &[
                    "...###.###...",
                    "..#WWW#WWW#..",
                    ".#WWWWWWWW#..",
                    "#WWGWWWGGW##.",
                    "#WGGBWGBBGSS#",
                    "#WGGBGGBBG#S#",
                    ".#GGBGGBBG#S#",
                    ".#GGBGGBBG#S#",
                    ".#GGBGGBBGSS#",
                    ".#GBBBBBBG##.",
                    ".#SWWWWWSS#..",
                    "..########...",
                ],
            );
        } else if art.ends_with("sabotaging_colleague.png") {
            self.prop(
                p,
                &[
                    ".#######.",
                    "#SS###SS#",
                    "#VVVVVVV#",
                    "#VVWWWVV#",
                    "#VWWWWWV#",
                    "#VWWWWWV#",
                    "#VWWWWWV#",
                    "#VVWVVVV#",
                    "#VVVVVVV#",
                    "#VVVVVVV#",
                    "#SSS#SSS#",
                    ".#######.",
                ],
            );
        } else if art.ends_with("housing_office.png") {
            self.prop(
                p,
                &[
                    ".###########.",
                    "#SSWWWWWWWWW#",
                    "#############",
                    "#RR#RRRRRRRR#",
                    "#WW#RWWWWWWR#",
                    "#RR#RW####WR#",
                    "#RR#RWWWWWWR#",
                    "#WW#RRRRRRRR#",
                    "#RR#RRRRRRRR#",
                    "#############",
                ],
            );
        } else if art.ends_with("gare_dealer.png") {
            self.prop(p, &[
                "##############",
                "#VVVVVVVVVVVV#",
                "#VGGGVWWWWWWV#",
                "#VGGGVWWWWVVV#",
                "#VVVVVVVVVVVV#",
                "#VWWWWWWWWWWV#",
                "#VVVVVVVVVVVV#",
                "##############",
            ]);
        } else if art.ends_with("pickpocket.png") {
            self.prop(p, &[
                "...#######...",
                "..#WWWWWWW#..",
                ".###########.",
                "#RRRRRRRRRRR#",
                "#RRRRRRBBBBB#",
                "#RRRRRRBGGGB#",
                "#RRRRRRBBBBB#",
                "#RRRRRRRRRRR#",
                ".###########.",
            ]);
        } else if art.ends_with("fake_collector.png") {
            self.prop(p, &[
                "..#######..",
                ".#WWWSSSW#.",
                "###########",
                "#RRRRRRRRR#",
                "#RWWWRWWWR#",
                "#RWWWWWWWR#",
                "#RRWWWWWRR#",
                "#RRRWWWRRR#",
                "#RRRRWRRRR#",
                "#RRRRRRRRR#",
                ".#SSSSSSS#.",
                "..#######..",
            ]);
        } else if art.ends_with("petition_scammer.png") {
            self.receipt(p, GOLD);
        } else if art.ends_with("beggar.png") {
            self.coin(p);
        } else if art.ends_with("campaigner.png") {
            self.prop(
                p,
                &[
                    "############",
                    "#RRRRRRRRRR#",
                    "#RWWRRWWWWR#",
                    "#RWWRRWWWRR#",
                    "#RRRRRRRRRR#",
                    "#RWWWWWWWWR#",
                    "#RRRRRRRRRR#",
                    "############",
                ],
            );
        } else if art.ends_with("exam_proctor.png") {
            self.receipt(p, RED);
        } else if art.ends_with("landlord.png") {
            self.ring(p + Vec2::X * 7., 6., GOLD);
            self.rect(a + Vec2::new(0., 8.), 15, 3, GOLD);
            self.rect(a + Vec2::new(0., 11.), 3, 5, GOLD);
            self.rect(a + Vec2::new(5., 11.), 3, 3, GOLD);
        } else if art.ends_with("police.png") {
            self.receipt(p, BLUE);
        } else if art.ends_with("politician.png") {
            for i in 0..32 {
                self.rect(
                    p + Vec2::new(i as f32, (i as f32 * 0.4).sin() * 4.),
                    1,
                    5,
                    RED,
                );
            }
            self.ring(p, 7., RED);
        } else if art.ends_with("shift_manager.png") {
            self.ring(p, 10., OUTLINE);
            self.ring(p, 9., GOLD);
            self.rect(p - Vec2::Y * 6., 2, 8, PAPER);
            self.rect(p, 6, 2, PAPER);
        } else {
            self.rect(a, 25, 16, OUTLINE);
            self.rect(a + Vec2::ONE, 23, 14, RED);
            self.rect(a + Vec2::new(9., 3.), 13, 10, PAPER);
            self.rect(a + Vec2::new(11., 5.), 9, 2, OUTLINE);
            for i in 0..4 {
                self.rect(a + Vec2::new(6., 1. + i as f32 * 4.), 1, 2, OUTLINE);
            }
        }
    }
    /// Catch a lethal projectile on the binder and kick it back into the gap
    /// between the fighters. The rebound ends well short of the opponent.
    fn deflect(&mut self, at: Vec2, age: f32, kind: ht_battle::CardKind, art: &str) {
        let t = age / 0.46;
        if !(0.0..1.0).contains(&t) {
            return;
        }
        let edge = at + Vec2::X * (2. + 6. * t);
        let alpha = (255. * (1. - t * t)) as u8;
        // A stepped, curved screen with a white leading edge.
        for y in -35i32..=35 {
            let inset = (y * y / 92) as f32;
            let p = edge + Vec2::new(-inset, y as f32);
            self.rect(p - Vec2::X * 9., 10, 1, [24, 156, 239, alpha / 3]);
            self.rect(p - Vec2::X * 3., 4, 1, [BLUE[0], BLUE[1], BLUE[2], alpha]);
            self.rect(p, 1, 1, [255, 255, 233, alpha]);
        }
        for i in -3..=3 {
            let dir = Vec2::from_angle(i as f32 * 0.48);
            let pos = edge + dir * (12. + (45. + (i % 2) as f32 * 12.) * t.sqrt());
            let r = ((1. - t) * 4.).ceil() as i32;
            let color = if i % 2 == 0 { BLUE } else { PAPER };
            self.rect(pos - Vec2::X * r as f32, 2 * r + 1, 1, color);
            self.rect(pos - Vec2::Y * r as f32, 1, 2 * r + 1, color);
        }
        if t < 0.84 {
            let p = at + Vec2::new(15. + 97. * t, 122. * t * t - 102. * t);
            match kind {
                CashIn => self.coin(p),
                DoubleStrike => self.receipt(p, RED),
                _ => self.strike(p, art),
            }
        } else {
            self.burst(at + Vec2::X * 96., (t - 0.84) / 0.16, BLUE);
        }
    }

    fn action(&mut self, clip: &Clip, points: [Vec2; 2], art: &str, ground: f32) {
        let play = &clip.play;
        let actor = usize::from(play.side == Side::Enemy);
        let source = points[actor];
        let target = points[1 - actor];
        let mods = if actor == 0 {
            &play.before.player_state
        } else {
            &play.before.enemy_state
        };
        let kind = play.card.kind;
        let t = clip.elapsed;
        let finisher = clip.finisher();
        // Stolen shield travels against the attack.
        let progress = (t / CONTACT).clamp(0., 1.);
        if t < CONTACT && play.result.stolen > 0 {
            let at = target.lerp(source, progress)
                + Vec2::Y * (24. * (progress * std::f32::consts::PI).sin());
            self.receipt(at, BLUE);
        }
        let appeal = actor == 0
            && play.card.twist == ht_battle::Twist::Appeal
            && play.result.bonus_damage > 0;
        let rally = actor == 0
            && play.card.twist == ht_battle::Twist::Rally
            && play.result.bonus_damage > 0;
        let caffeine = actor == 0 && mods.caffeinated && kind.is_attack();
        // A perk spark follows the extra shield or next-hit pip at contact.
        if play.result.triggered != ht_battle::Passive::None {
            let origin = points[1];
            let (offset, color) = if play.result.shield > 0 || play.result.phase_shield > 0 {
                (Vec2::new(-7., 24.), BLUE)
            } else {
                (Vec2::new(-10., -8.), GOLD)
            };
            let age = (t - clip.perk_contact()) / 0.3;
            if (0.0..1.0).contains(&age) {
                for i in 0..8 {
                    let dir = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                    let pos = origin + offset + dir * (12. + age * 20.);
                    let r = (3. * (1. - age)).ceil() as i32;
                    self.rect(pos - Vec2::X * r as f32, 2 * r + 1, 1, color);
                    self.rect(pos - Vec2::Y * r as f32, 1, 2 * r + 1, color);
                }
            }
        }
        let ink = match kind {
            Defense => BLUE,
            Expose => PINK,
            PowerTrip => GREEN,
            WebSearch | CashIn => GOLD,
            _ => RED,
        };
        if matches!(kind, Defense | PowerTrip | WebSearch) {
            self.burst(source, (t - CONTACT) / 0.22, ink);
            if t < CONTACT {
                let k = 1. - t / CONTACT;
                match kind {
                    Defense => {
                        for i in -1..=1 {
                            self.receipt(
                                source + Vec2::new(i as f32 * 12., k * 60. - (i * 6) as f32),
                                BLUE,
                            );
                        }
                    }
                    PowerTrip => self.seal(source - Vec2::Y * k * 38.),
                    _ => self.ring(source, 5. + 18. * k, ink),
                }
            }
            return;
        }
        let dir = if actor == 0 { 1. } else { -1. };
        if play.result.shield_spent > 0 && t < 0.13 {
            self.ring(source, 24. - t * 115., GOLD);
        }
        for i in 0..play.result.hits.len().max(1) {
            let clock = t - i as f32 * SECOND;
            let delay = release_time(kind);
            let hit = play.result.hits.get(i);
            let block = hit.is_some_and(|h| h.blocked > 0);
            let to = target + Vec2::new(if block { 0. } else { dir * 26. }, 10. + i as f32 * 10.);
            if clock >= CONTACT {
                let age = (clock - CONTACT) / 0.21;
                if clip.saved_by_shield() && i + 1 == play.result.hits.len() {
                    self.deflect(to, t - clip.last_contact(), kind, art);
                    continue;
                }
                if let Some(combo) = finisher
                    && clip.first_damage_index() == Some(i)
                {
                    self.finisher(to, clock - CONTACT, combo);
                    if combo == Finisher::Appeal {
                        self.avalanche(to, ground, mods.files, clock - CONTACT);
                    }
                }
                if caffeine && hit.is_some_and(|h| h.damage > 0) {
                    self.splash(to, clock - CONTACT, i == 1);
                }
                self.burst(to, age, if block { BLUE } else { ink });
                if kind == Expose && age < 0.65 {
                    self.stamp(to, 11. + 13. * (1. - age * 1.5));
                }
                continue;
            }
            if clock < delay {
                continue;
            }
            let progress = (clock - delay) / (CONTACT - delay);
            // Combo props need room above the projectile for steam and waves.
            // Send them below the caption, with the second hit on a lower arc.
            let arc = if appeal || rally || caffeine {
                if i == 0 { 10. } else { 33. }
            } else if i == 0 {
                -33.
            } else {
                18.
            };
            let p = source.lerp(to, progress)
                + Vec2::Y * (arc * (std::f32::consts::PI * progress).sin());
            let trail = if mods.temporary > 0 { GOLD } else { ink };
            if caffeine {
                self.caffeine_trail(source, to, arc, progress);
            } else {
                for j in 0..3 {
                    self.rect(
                        p + Vec2::new(if dir > 0. { -30. } else { 9. }, (j - 1) as f32 * 5.),
                        18 - j * 3,
                        2,
                        trail,
                    );
                }
            }
            if i == 0 {
                if appeal {
                    self.appeal(source, to, progress, mods.files);
                } else if rally {
                    self.rally(p, mods.allies, progress);
                }
                for j in 0..mods.combo.min(6) {
                    self.rect(
                        p + Vec2::new(-dir * (18. + j as f32 * 6.), -10.),
                        4,
                        4,
                        GOLD,
                    );
                }
            }
            match kind {
                CashIn => self.coin(p),
                DoubleStrike if caffeine || finisher == Some(Finisher::Coffee) => {
                    self.espresso(p, clock)
                }
                DoubleStrike => self.receipt(p, ink),
                Expose => self.stamp(p, 9.),
                _ => self.strike(p, if actor == 0 { "" } else { art }),
            }
        }
    }
}

pub(crate) fn draw(
    mut commands: Commands,
    time: Res<Time>,
    view: Res<BattleView>,
    dialog: Res<ht_battle_view::BattleDialog>,
    playback: Res<BattlePlayback>,
    reduced: Res<ReducedMotion>,
    health: Res<crate::battle_health::CriticalHealth>,
    mut images: ResMut<Assets<Image>>,
    plane: Query<(Entity, &ImageNode, &Node), With<Overlay>>,
) {
    let motion = &playback.motion;
    let active = motion.active();
    let frame = active.map(Clip::frame);
    let active = active.filter(|clip| clip.reply.is_none());
    let fight = frame.as_ref().or(motion.opening.as_ref());
    let Some(stage) = view
        .stage
        .as_ref()
        .filter(|s| s.size.x > 0. && s.size.y > 0. && !s.opponent.ends_with("jury.png"))
        .filter(|_| !playback.transition.active())
        .filter(|_| fight.is_some() || playback.ending.is_some())
    else {
        for (entity, _, _) in &plane {
            commands.entity(entity).despawn();
        }
        return;
    };
    let scale = WIDTH as f32 / stage.size.x;
    let height = (stage.size.y * scale).round().clamp(1., 1024.) as u32;
    let node = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(stage.top),
        left: Val::Px(0.),
        width: Val::Px(stage.size.x),
        height: Val::Px(stage.size.y),
        ..default()
    };
    let mut handle = None;
    for (entity, img, old) in &plane {
        if old.width == node.width && old.height == node.height && old.top == node.top {
            handle = Some(img.image.clone());
        } else {
            commands.entity(entity).despawn();
        }
    }
    let handle = handle.unwrap_or_else(|| {
        let mut image = Image::new(
            Extent3d {
                width: WIDTH as u32,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; WIDTH as usize * height as usize * 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.sampler = ImageSampler::nearest();
        let handle = images.add(image);
        commands.spawn((
            Overlay,
            GlobalZIndex(7),
            node,
            ImageNode::new(handle.clone()),
            Pickable::IGNORE,
        ));
        handle
    });
    let Some(mut image) = images.get_mut(&handle) else {
        return;
    };
    let Some(pixels) = image.data.as_deref_mut() else {
        return;
    };
    pixels.fill(0);
    let mut canvas = Canvas(pixels);
    if let Some(ending) = &playback.ending {
        canvas.verdict(stage, scale, ending, reduced.0);
        return;
    }
    let Some(fight) = fight else { return };
    if health.active() {
        canvas.vignette(health.pulse);
    }
    let points = stage.casting_points().map(|p| p * scale);
    let now = if reduced.0 { 0. } else { time.elapsed_secs() };
    if !reduced.0 && stage.background.ends_with("/market.png") {
        // Keep the snowfall sparse so it reads separately from impact sparks.
        let bounds = stage.size * scale;
        for i in 0..42 {
            let z = i as f32;
            let x = (z * 0.618).fract() * bounds.x + (now + z).sin() * 4.;
            let y = (z * 31.7 + now * (6. + z % 7.)) % bounds.y;
            canvas.rect(Vec2::new(x, y), 1 + i % 2, 1 + i % 2, [235, 248, 255, 170]);
        }
    }
    // Tiny stepped reflections along the two lamp pools on the Grund pavement.
    if !reduced.0 && stage.background.ends_with("grund.png") {
        let backdrop = stage.backdrop_rect();
        let w = backdrop.width();
        let h = backdrop.height();
        for i in 0..10 {
            let beat = (now * 2. + i as f32 * 2.7).sin().max(0.);
            let x = if i % 2 == 0 { 0.077 } else { 0.936 };
            let pos = (backdrop.center()
                + Vec2::new(
                    w * (x - 0.5) + 15. * (i as f32).sin(),
                    h * (0.255 + i as f32 * 0.008),
                ))
                * scale;
            canvas.rect(
                pos,
                (9. * beat) as i32,
                1,
                [255, 209, 111, (185. * beat) as u8],
            );
        }
    }
    let ground = (stage.size.y - stage.ground_offset()) * scale;
    if fight.standing() == ht_battle::Standing::Continues {
        canvas.classmates(
            fight.player_state.allies,
            ground,
            active.filter(|_| !reduced.0),
        );
    }
    for (i, m) in [&fight.player_state, &fight.enemy_state]
        .into_iter()
        .enumerate()
    {
        // A kneeling fighter's face is at the height of the weakness stamp.
        // Clear persistent props on the lethal contact, but keep the impact below.
        if fight.standing() != ht_battle::Standing::Continues {
            break;
        }
        let at = points[i];
        let dir = if i == 0 { 1. } else { -1. };
        let bob = (now * 3.).sin() * 1.5;
        let mut shield = at + Vec2::new(dir * 7., 24. + bob);
        if let Some(clip) = active
            && clip.play.result.shield_spent > 0
            && i == usize::from(clip.play.side == Side::Enemy)
            && !reduced.0
        {
            shield = shield.lerp(at, (clip.elapsed / 0.13).min(1.));
        }
        let projected = if i == 0 && !playback.busy() {
            dialog
                .0
                .as_ref()
                .and_then(|d| d.scene.as_ref()?.projected_shield)
        } else {
            None
        }
        .unwrap_or(m.shield);
        let spending = projected < m.shield;
        let stack = |j: i32| shield + Vec2::new(dir * j as f32 * 6., -5. * j as f32);
        for j in 0..m.shield.min(4) {
            canvas.receipt(stack(j), if spending { GOLD } else { BLUE });
        }
        if spending {
            // The same coin leaves the student's hand on Cash In.
            canvas.coin(stack(m.shield.min(4) - 1));
        } else if projected > m.shield {
            for j in m.shield.min(3)..projected.min(4) {
                canvas.pending_guard(stack(j));
            }
        }
        if m.weak > 0 {
            // The exhausted student's face sits where the usual stamp goes.
            let offset = if i == 0 && health.active() {
                Vec2::new(-0.74 * stage.actor_height(stage.player_ratio) * scale, -15.)
            } else {
                Vec2::new(-dir * 26., 10.)
            };
            canvas.stamp(at + offset, 11.);
        }
        if m.growth > 0 {
            canvas.seal(at + Vec2::new(-dir * 66., -17.));
        }
        let releasing = !reduced.0
            && active.is_some_and(|clip| {
                clip.play.card.kind.is_attack()
                    && i == usize::from(clip.play.side == Side::Enemy)
                    && clip.elapsed >= 0.095
            });
        for j in 0..if releasing { 0 } else { m.combo.min(6) } {
            let p = at + Vec2::new(dir * (10. + j as f32 * 7.), -8. + bob);
            canvas.rect(p, 6, 6, OUTLINE);
            canvas.rect(p + Vec2::ONE, 4, 4, GOLD);
        }
        if m.temporary > 0 {
            for j in 0..12 {
                let t = (now * 0.68 + j as f32 / 12.).fract();
                let p = at + Vec2::new(-dir * 4. + (t * 9. + now * 2.).sin() * 2.5, -8. - t * 22.);
                let mut color = GOLD;
                color[3] = ((1. - t) * 255.) as u8;
                canvas.rect(p, 4, 3, color);
            }
        }
    }
    if !reduced.0
        && let Some(clip) = active
    {
        canvas.action(clip, points, &stage.opponent, ground);
    }
}
