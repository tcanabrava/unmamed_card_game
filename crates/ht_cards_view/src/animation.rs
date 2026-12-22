//! Card motion independent of rules and gameplay randomness.
use bevy::prelude::*;
use std::collections::BTreeMap;
#[derive(Clone, Copy)]
pub struct CardPose {
    pub left: f32,
    pub top: f32,
    pub transform: UiTransform,
}
#[derive(Resource, Default)]
pub struct CardPoses(pub BTreeMap<String, CardPose>);
#[derive(Component)]
pub struct CardTween {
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
pub fn animate_cards(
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
pub struct CardExit {
    pub destination: Option<Vec2>,
    pub elapsed: f32,
    pub left: f32,
    pub top: f32,
    pub transform: UiTransform,
}
pub fn animate_departing_cards(
    mut commands: Commands,
    time: Res<Time>,
    mut cards: Query<(Entity, &mut CardExit, &mut Node, &mut UiTransform)>,
) {
    for (entity, mut exit, mut node, mut transform) in &mut cards {
        exit.elapsed += time.delta_secs();
        let t = (exit.elapsed
            / if exit.destination.is_some() {
                0.16
            } else {
                0.4
            })
        .min(1.);
        let ease = t * t * (3. - 2. * t);
        let start = Vec2::new(exit.left, exit.top);
        let to = exit.destination.unwrap_or(start + Vec2::new(180., 240.));
        let position = start.lerp(to, ease);
        node.left = Val::Px(position.x);
        node.top = Val::Px(position.y);
        transform.translation = exit.transform.translation;
        transform.rotation = exit.transform.rotation.slerp(Rot2::degrees(30.), ease);
        transform.scale = exit.transform.scale.lerp(Vec2::splat(0.15), ease);
        if t >= 1. {
            commands.entity(entity).despawn();
        }
    }
}

#[derive(Component)]
pub struct FanCard {
    pub rest: UiTransform,
    pub hover: UiTransform,
    pub z: i32,
    pub hovered: bool,
}
