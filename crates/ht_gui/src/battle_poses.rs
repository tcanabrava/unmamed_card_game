//! Map the rules timeline to discrete, foot-aligned character drawings.
use crate::battle_feedback::{BattlePlayback, CONTACT, Clip, SECOND};
use crate::battle_health::CriticalHealth;
use bevy::prelude::*;
use ht_battle::{CardKind, Side, Standing};
use ht_battle_view::{
    BattleBackdrop, BattleView, BattleViewSystems, Combatant, HitFlashMaterial, ReducedMotion,
};

pub(crate) struct ShowcasePlugin;
impl Plugin for ShowcasePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::battle_options::BattleOptionsPlugin::default())
            .init_resource::<crate::battle_sound::Muted>()
            .init_resource::<CriticalHealth>()
            .add_systems(
                Update,
                crate::battle_health::update.after(BattleViewSystems),
            )
            .add_systems(
                PreUpdate,
                crate::battle_sound::toggle.after(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                (
                    animate,
                    crate::battle_fx::draw,
                    crate::battle_sound::play,
                    crate::enemy_card::show,
                    crate::battle_ending::show,
                )
                    .after(crate::battle_health::update),
            )
            .add_systems(
                PostUpdate,
                crate::cards::refresh_rehearsal
                    .before(crate::localization::translate_text)
                    .before(crate::battle_art::illustrate),
            )
            .add_systems(
                PostUpdate,
                (
                    crate::battle_art::illustrate,
                    crate::battle_art::certify,
                    crate::battle_combo::highlight,
                )
                    .before(bevy::ui::UiSystems::Layout),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pose {
    Ready,
    Reach,
    Rest,
    Windup,
    Throw,
    Guard,
    Hurt,
    Win,
    Lose,
}

fn outcome(actor: Side, winner: Side) -> Pose {
    if actor == winner {
        Pose::Win
    } else {
        Pose::Lose
    }
}

fn movement(actor: Side, clip: &Clip, reduced: bool) -> Pose {
    if let Some(face) = &clip.reply {
        return if !reduced && actor == Side::Enemy && face.age < crate::enemy_card::DEAL {
            Pose::Reach
        } else {
            Pose::Ready
        };
    }
    let t = clip.elapsed;
    let play = &clip.play;
    if t >= clip.last_contact() + 0.18 {
        match play.after.standing() {
            Standing::Won => return outcome(actor, Side::Player),
            Standing::Lost => return outcome(actor, Side::Enemy),
            Standing::Continues if actor == Side::Enemy && crate::battle_pair::one_down(play) => {
                return Pose::Lose;
            }
            Standing::Continues => {}
        }
    }
    if actor == play.side {
        if t > clip.last_contact() + 0.06 {
            return Pose::Ready;
        }
        return match play.card.kind {
            CardKind::Defense => Pose::Guard,
            CardKind::PowerTrip => Pose::Reach,
            CardKind::WebSearch if !reduced && t < 0.09 => Pose::Reach,
            CardKind::WebSearch => Pose::Rest,
            _ if !reduced && t < 0.105 => Pose::Windup,
            _ => Pose::Throw,
        };
    }
    if clip.saved_by_shield() && (CONTACT - 0.09..clip.last_contact() + 0.42).contains(&t) {
        return Pose::Guard;
    }
    for (i, hit) in play.result.hits.iter().enumerate().rev() {
        let age = t - CONTACT - i as f32 * SECOND;
        if (0.0..0.17).contains(&age) && hit.damage > 0 {
            return Pose::Hurt;
        }
        if (-0.09..0.16).contains(&age) && hit.blocked > 0 {
            return Pose::Guard;
        }
    }
    Pose::Ready
}

fn pose(actor: Side, playback: &BattlePlayback, now: f32, reduced: bool, tired: bool) -> Pose {
    if let Some(clip) = playback.motion.active() {
        return movement(actor, clip, reduced);
    }
    if let Some(winner) = playback.ending.as_ref().and_then(|e| e.winner()) {
        return outcome(actor, winner);
    }
    if reduced || tired || playback.transition.active() {
        return Pose::Ready;
    }
    // Offset idle gestures so the two characters never drink and check their watch together.
    let phase = (now + if actor == Side::Player { 0. } else { 3.1 }) % 6.2;
    match phase {
        5.3..5.46 | 6.03..6.2 => Pose::Reach,
        5.46..6.03 => Pose::Rest,
        _ => Pose::Ready,
    }
}

pub(crate) mod frames;

#[derive(Default)]
struct Sheet {
    id: &'static str,
    image: Handle<Image>,
}

fn animate(
    time: Res<Time>,
    playback: Res<BattlePlayback>,
    reduced: Res<ReducedMotion>,
    view: Res<BattleView>,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    mut sheets: Local<[Sheet; 3]>,
    student: Option<Res<crate::student_look::StudentArt>>,
    mut exhausted: Local<Option<Handle<Image>>>,
    health: Res<CriticalHealth>,
    mut materials: ResMut<Assets<HitFlashMaterial>>,
    mut actors: Query<(&Combatant, &MaterialNode<HitFlashMaterial>, &mut Node)>,
    mut backdrop: Query<&mut ImageNode, With<BattleBackdrop>>,
) {
    let Some(stage) = view
        .stage
        .as_ref()
        .filter(|s| !s.opponent.ends_with("/jury.png"))
    else {
        return;
    };
    // Ramp the backdrop down during the throw, then let the lights come back on.
    let dim = playback
        .motion
        .active()
        .filter(|_| !reduced.0)
        .map_or(0., |a| {
            if let Some(face) = &a.reply {
                return 0.62 * face.focus();
            }
            if a.finisher().is_none() {
                return 0.;
            }
            (a.elapsed / 0.18).min(1.) * (1. - (a.elapsed - a.last_contact()) / 0.35).clamp(0., 1.)
        });
    let dim = playback.ending.as_ref().map_or(dim, |e| {
        if reduced.0 { 0.72 } else { 0.72 * e.entrance() }
    });
    let strain = if health.active() { 1. - dim } else { 0. };
    let tint = Color::srgb(
        0.86 - 0.44 * dim,
        0.84 - 0.48 * dim - 0.14 * strain,
        0.92 - 0.32 * dim - 0.12 * strain,
    );
    let tired_sprite =
        exhausted.get_or_insert_with(|| assets.load("battle/characters/student-exhausted.png"));
    for mut image in &mut backdrop {
        if image.color != tint {
            image.color = tint;
        }
    }
    for (who, material, mut node) in &mut actors {
        let (side, sheet, path, center) = match who {
            Combatant::Player => (Side::Player, &mut sheets[0], &stage.player, 0.19),
            Combatant::Opponent => (Side::Enemy, &mut sheets[1], &stage.opponent, 0.81),
            Combatant::Companion => {
                let Some(path) = &stage.companion else {
                    continue;
                };
                let across = stage.companion_feet().x / stage.size.x.max(1.);
                (Side::Enemy, &mut sheets[2], path, across)
            }
        };
        let behind = *who == Combatant::Companion;
        let Some((id, table)) = path
            .strip_prefix("battle/characters/")
            .and_then(|path| path.strip_suffix(".png"))
            .and_then(frames::lookup)
        else {
            continue;
        };
        if sheet.id != id {
            sheet.id = id;
            sheet.image = assets.load(format!("battle/characters/{id}-poses.png"));
        }
        let tired = side == Side::Player && health.active();
        let frame = if behind && playback.motion.busy() {
            Pose::Ready
        } else {
            // Out of step with the one in front.
            let now = time.elapsed_secs() + if behind { 1.7 } else { 0. };
            pose(side, &playback, now, reduced.0, tired)
        };
        let worn = student
            .as_ref()
            .filter(|_| side == Side::Player)
            .and_then(|s| s.outfit.as_ref());
        let (handle, [l, t, r, b, pivot], scale) = if let Some(outfit) = worn {
            match &outfit.tired {
                Some((image, bounds)) if tired && frame == Pose::Ready => {
                    let height = bounds[3] - bounds[1];
                    (image, *bounds, stage.actor_height(1.) * 0.84 / height)
                }
                _ => (
                    &outfit.poses,
                    outfit.frames[frame as usize],
                    stage.actor_height(1.) / 390.,
                ),
            }
        } else if tired && frame == Pose::Ready && images.contains(tired_sprite.id()) {
                // Source bounds and midpoint between the boots, at the same
                // ground line as the nine atlas poses.
                (
                    &*tired_sprite,
                    [116., 100., 1069., 1179., 558.],
                    stage.actor_height(1.) * 0.84 / 1079.,
                )
            } else {
                (
                    &sheet.image,
                    table[frame as usize].map(|n| n as f32),
                    stage.actor_height(1.) / 390.,
                )
            };
        let Some(image) = images.get(handle) else {
            continue;
        };
        let scale = scale * if behind { ht_battle_view::Stage::COMPANION_SCALE } else { 1. };
        let size = image.size_f32();
        let region = Vec4::new(l / size.x, t / size.y, (r - l) / size.x, (b - t) / size.y);
        if materials
            .get(material)
            .is_some_and(|m| m.region == region && m.image == *handle)
        {
            continue;
        }
        let Some(mut mat) = materials.get_mut(material) else {
            continue;
        };
        mat.image = handle.clone();
        mat.region = region;
        node.left = Val::Px((center * stage.size.x - (pivot - l) * scale).round());
        let ground = if behind {
            stage.companion_feet().y
        } else {
            stage.ground_offset()
        };
        node.bottom = Val::Px(ground.round());
        node.width = Val::Px(((r - l) * scale).round());
        node.height = Val::Px(((b - t) * scale).round());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_battle::{Card, Fight};
    #[test]
    fn every_fighter_has_nine_separate_frames() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        for id in data.enemies.keys().map(String::as_str).chain(["student"]) {
            let (sheet, frames) =
                frames::lookup(id).unwrap_or_else(|| panic!("missing poses for {id}"));
            let bytes = std::fs::read(format!(
                "{}/../../assets/battle/characters/{sheet}-poses.png",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap();
            let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
            for (i, &[left, top, right, bottom, pivot]) in frames.iter().enumerate() {
                assert!(
                    left < pivot
                        && pivot < right
                        && right <= width
                        && top < bottom
                        && bottom <= height,
                    "{id} pose {i}"
                );
                for &[x, y, r, b, _] in &frames[..i] {
                    assert!(
                        left >= r || top >= b || right <= x || bottom <= y,
                        "{id} pose {i} overlaps"
                    );
                }
            }
        }
    }

    #[test]
    fn shielded_first_contact_and_lethal_second_have_separate_poses() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 1, 12, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.enemy_state.shield = 1;
        let play = fight
            .play_recorded(Side::Player, Card::new(CardKind::DoubleStrike, 1))
            .unwrap();
        let mut clip = Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play,
            elapsed: 0.,
        };
        assert_eq!(movement(Side::Player, &clip, false), Pose::Windup);
        clip.elapsed = CONTACT;
        assert_eq!(movement(Side::Enemy, &clip, false), Pose::Guard);
        clip.elapsed += SECOND + 0.01;
        assert_eq!(movement(Side::Enemy, &clip, false), Pose::Hurt);
        clip.elapsed += 0.2;
        assert_eq!(movement(Side::Enemy, &clip, false), Pose::Lose);
        assert_eq!(movement(Side::Player, &clip, false), Pose::Win);
    }
}
