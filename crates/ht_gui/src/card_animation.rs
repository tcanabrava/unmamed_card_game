//! Presentation clocks and poses survive UI rebuilds and never touch the rules RNG.
use crate::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(crate) struct CardPose {
    pub left: f32,
    pub top: f32,
    pub transform: UiTransform,
}
#[derive(Resource, Default)]
pub(crate) struct CardPoses(pub BTreeMap<String, CardPose>);
#[derive(Component)]
pub(crate) struct CardTween {
    pub key: String,
    pub left: f32,
    pub top: f32,
}
fn px(v: Val) -> f32 {
    if let Val::Px(n) = v { n } else { 0. }
}
fn approach(current: f32, target: f32, fraction: f32) -> f32 {
    let value = current + (target - current) * fraction;
    if (target - value).abs() < 0.05 {
        target
    } else {
        value
    }
}
pub(crate) fn animate_cards(
    time: Res<Time>,
    mut poses: ResMut<CardPoses>,
    mut cards: Query<(&CardTween, &FanCard, &mut Node, &mut UiTransform)>,
) {
    let fraction = 1. - (-14. * time.delta_secs()).exp();
    // A small hand-sized cache: removed cards cannot leak poses into a later draw.
    let mut current = BTreeMap::new();
    for (tween, fan, mut node, mut tf) in &mut cards {
        node.left = Val::Px(approach(px(node.left), tween.left, fraction));
        node.top = Val::Px(approach(px(node.top), tween.top, fraction));
        let target = if fan.hovered { fan.hover } else { fan.rest };
        tf.translation.x = Val::Px(approach(
            px(tf.translation.x),
            px(target.translation.x),
            fraction,
        ));
        tf.translation.y = Val::Px(approach(
            px(tf.translation.y),
            px(target.translation.y),
            fraction,
        ));
        tf.scale = tf.scale.lerp(target.scale, fraction);
        tf.rotation = tf.rotation.slerp(target.rotation, fraction);
        current.insert(
            tween.key.clone(),
            CardPose {
                left: px(node.left),
                top: px(node.top),
                transform: *tf,
            },
        );
    }
    poses.0 = current;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smoothing_is_frame_rate_independent_and_does_not_overshoot() {
        let mut x = 0.;
        for _ in 0..60 {
            x = approach(x, 100., 1. - (-14.0_f32 / 60.).exp());
        }
        let mut y = 0.;
        for _ in 0..120 {
            y = approach(y, 100., 1. - (-14.0_f32 / 120.).exp());
        }
        assert!((x - y).abs() < 0.1 && x <= 100. && y <= 100.);
    }
}

#[derive(Component)]
pub(crate) struct CardExit {
    elapsed: f32,
    left: f32,
    top: f32,
    transform: UiTransform,
}
/// Keep a played card visible long enough to leave the hand instead of popping away.
pub(crate) fn departing_cards(
    commands: &mut Commands,
    fonts: &Fonts,
    state: &UiState,
    poses: &CardPoses,
) {
    let keys: std::collections::BTreeSet<_> = state
        .game
        .hand
        .iter()
        .enumerate()
        .map(|(i, id)| {
            format!(
                "{}:{}:{}",
                state.game.seed,
                id,
                state.game.hand[..i]
                    .iter()
                    .filter(|other| *other == id)
                    .count()
            )
        })
        .collect();
    for (key, pose) in &poses.0 {
        if keys.contains(key) || !key.starts_with(&format!("{}:", state.game.seed)) {
            continue;
        }
        let Some(id) = key
            .split(':')
            .nth(1)
            .filter(|id| state.data.cards.contains_key(*id))
        else {
            continue;
        };
        commands
            .spawn((
                CardExit {
                    elapsed: 0.,
                    left: pose.left,
                    top: pose.top,
                    transform: pose.transform,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(pose.left),
                    top: Val::Px(pose.top),
                    width: Val::Px(CARD_W),
                    height: Val::Px(CARD_H),
                    border_radius: BorderRadius::all(Val::Px(14.)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(CARD_FACE),
                pose.transform,
                GlobalZIndex(60),
                Pickable::IGNORE,
            ))
            .with_children(|c| card_face(c, fonts, state, id));
    }
}
pub(crate) fn animate_departing_cards(
    mut commands: Commands,
    time: Res<Time>,
    mut cards: Query<(Entity, &mut CardExit, &mut Node, &mut UiTransform)>,
) {
    for (entity, mut exit, mut node, mut transform) in &mut cards {
        exit.elapsed += time.delta_secs();
        let t = (exit.elapsed / 0.4).min(1.);
        let ease = t * t * (3. - 2. * t);
        node.left = Val::Px(exit.left + ease * 180.);
        node.top = Val::Px(exit.top + ease * 240.);
        transform.translation = exit.transform.translation;
        transform.rotation = exit.transform.rotation.slerp(Rot2::degrees(30.), ease);
        transform.scale = exit.transform.scale.lerp(Vec2::splat(0.15), ease);
        if t >= 1. {
            commands.entity(entity).despawn();
        }
    }
}
