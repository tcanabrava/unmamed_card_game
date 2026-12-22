//! Enemy cards travel from the casting hand to the middle of the viewport.
use crate::battle_feedback::BattlePlayback;
use crate::battle_options::{BattleOptions, Timing};
use bevy::picking::prelude::{PointerButton, PointerPress};
use bevy::prelude::*;
use ht_battle::CardKind;
use ht_battle_view::{BattleDialog, BattleView, ReducedMotion};

pub(crate) struct Face {
    pub role: String,
    pub joke: String,
    pub effect: String,
    pub age: f32,
    pub waiting: bool,
}

pub(crate) const DEAL: f32 = 0.28;
const READ_END: f32 = DEAL + 1.;
const CLEAR: f32 = 0.14;

impl Face {
    /// F1 can hold the fully dealt card, never a half-shrunk transition.
    pub fn advance(
        &mut self,
        dt: f32,
        timing: Timing,
        keys: Option<&ButtonInput<KeyCode>>,
    ) -> bool {
        let hold = keys.is_some_and(|k| k.pressed(KeyCode::F1)) && self.age <= READ_END;
        self.waiting = false;
        let fast = timing.read_seconds.is_some() && keys.is_some_and(|k| k.pressed(KeyCode::Space));
        let mut seconds = dt * if fast && !hold { 4. } else { 1. };
        // Keep the pose timeline normalized. A frame crossing a phase boundary
        // spends only its remaining real time at the next phase's rate.
        for (end, rate) in [
            (DEAL, Some(timing.rate())),
            (READ_END, timing.read_seconds.map(|n| 1. / n as f32)),
            (READ_END + CLEAR, Some(timing.rate())),
        ] {
            if self.age < end {
                let Some(rate) = rate else {
                    self.waiting = true;
                    return false;
                };
                let remaining = (end - self.age) / rate;
                if seconds < remaining {
                    self.age += seconds * rate;
                    return false;
                }
                self.age = end;
                seconds -= remaining;
            }
            if hold && end == READ_END {
                return false;
            }
        }
        true
    }

    pub fn acknowledge(&mut self) {
        if self.waiting {
            self.age = READ_END;
            self.waiting = false;
        }
    }

    pub fn centered(&self) -> bool {
        (DEAL..=READ_END).contains(&self.age)
    }

    pub fn focus(&self) -> f32 {
        (self.age / DEAL).min(1.) * (1. - (self.age - READ_END) / CLEAR).clamp(0., 1.)
    }
}

#[derive(Component)]
pub(crate) struct ReplyCard {
    index: usize,
    size: Vec2,
}

/// A held key or a press during the flight must never skip the next joke.
pub(crate) fn confirm(
    options: Res<BattleOptions>,
    mut playback: ResMut<BattlePlayback>,
    keys: Res<ButtonInput<KeyCode>>,
    mut presses: MessageReader<PointerPress>,
    cards: Query<(), With<ReplyCard>>,
) {
    if options.block_input {
        presses.clear();
        return;
    }
    let clicked = presses
        .read()
        .any(|press| press.button == PointerButton::Primary && cards.contains(press.entity));
    if (clicked || keys.just_pressed(KeyCode::Space))
        && let Some(face) = playback.motion.current_reply_mut()
    {
        face.acknowledge();
    }
}

fn accent(kind: CardKind) -> Color {
    use CardKind::*;
    match kind {
        Attack | DoubleStrike => Color::srgb(0.68, 0.10, 0.14),
        CashIn => Color::srgb(0.63, 0.08, 0.29),
        Defense => Color::srgb(0.05, 0.28, 0.56),
        Expose => Color::srgb(0.48, 0.12, 0.58),
        WebSearch => Color::srgb(0.61, 0.24, 0.02),
        PowerTrip => Color::srgb(0.03, 0.37, 0.27),
    }
}

fn pose(age: f32, from: Vec2, reduced: bool) -> UiTransform {
    if reduced {
        return UiTransform::IDENTITY;
    }
    let flight = (age / DEAL).clamp(0., 1.);
    let remaining = (1. - flight).powi(2);
    let exit = ((age - READ_END) / CLEAR).clamp(0., 1.).powi(2);
    let arc = from.length() * 0.21 * (4. * flight * (1. - flight));
    let offset = from * remaining - Vec2::Y * arc;
    UiTransform {
        translation: Val2::px(offset.x, offset.y),
        scale: Vec2::splat(1. - 0.82 * remaining - 0.96 * exit),
        rotation: Rot2::degrees(22. * remaining - 7. * exit),
    }
}

pub(crate) fn show(
    mut commands: Commands,
    playback: Res<BattlePlayback>,
    view: Res<BattleView>,
    dialog: Res<BattleDialog>,
    assets: Res<AssetServer>,
    reduced: Res<ReducedMotion>,
    mut cards: Query<(Entity, &ReplyCard, &mut UiTransform)>,
) {
    let motion = &playback.motion;
    let active = motion.active().and_then(|clip| {
        Some((
            clip,
            clip.reply.as_ref()?,
            view.stage.as_ref()?,
            dialog.0.as_ref()?,
        ))
    });
    let Some((clip, face, stage, hud)) = active else {
        for (entity, ..) in &mut cards {
            commands.entity(entity).despawn();
        }
        return;
    };
    let viewport = stage.size + Vec2::Y * stage.top;
    let center = viewport * 0.5;
    let hand = stage.casting_points()[1] + Vec2::Y * stage.top;
    let transform = pose(face.age, hand - center, reduced.0);
    for (entity, old, mut pose) in &mut cards {
        if old.index == motion.completed && old.size == viewport {
            *pose = transform;
            return;
        }
        commands.entity(entity).despawn();
    }

    let ink = Color::srgb(0.09, 0.07, 0.15);
    let paper = Color::srgb(1., 0.96, 0.85);
    let gold = Color::srgb(1., 0.81, 0.35);
    let color = accent(clip.play.card.kind);
    let scale = (viewport.y / 900.).min(viewport.x / 980.).clamp(0.58, 1.18);
    let px = |n: f32| Val::Px(n * scale);
    let width = 310.;
    let height = 416.;
    let label = |value: &str, size: f32, color: Color, bold| {
        (
            Text::new(value.to_owned()),
            TextFont::from_font_size(size * scale).with_font(if bold {
                hud.bold.clone()
            } else {
                hud.regular.clone()
            }),
            TextColor(color),
            TextLayout::new(Justify::Center, bevy::text::LineBreak::WordOrCharacter),
            Node {
                width: Val::Percent(100.),
                min_width: Val::Px(0.),
                flex_shrink: 0.,
                ..default()
            },
            Pickable::IGNORE,
        )
    };
    let number = motion.completed + 1;
    let count = motion.plan.len().max(number);
    commands
        .spawn((
            ReplyCard {
                index: motion.completed,
                size: viewport,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(center.x - width * scale / 2.),
                top: Val::Px(center.y - height * scale / 2.),
                width: px(width),
                height: px(height),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(5.)),
                border_radius: BorderRadius::all(px(15.)),
                padding: UiRect::all(px(6.)),
                ..default()
            },
            transform,
            BackgroundColor(paper),
            BorderColor::all(ink),
            BoxShadow::new(
                Color::srgba(0.02, 0.01, 0.08, 0.55),
                px(6.),
                px(10.),
                px(1.),
                px(8.),
            ),
            GlobalZIndex(65),
            Pickable::default(),
        ))
        .with_children(|card| {
            // A window onto the same arena, with the opponent in close-up.
            card.spawn((
                Node {
                    width: Val::Percent(100.),
                    height: px(152.),
                    flex_shrink: 0.,
                    overflow: Overflow::clip(),
                    border: UiRect::all(px(3.)),
                    border_radius: BorderRadius::all(px(7.)),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BorderColor::all(ink),
                BackgroundColor(color),
                Pickable::IGNORE,
            ))
            .with_children(|art| {
                art.spawn((
                    ImageNode {
                        color: Color::srgb(0.69, 0.64, 0.75),
                        image_mode: NodeImageMode::Stretch,
                        ..ImageNode::new(assets.load(stage.background.clone()))
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.),
                        height: Val::Percent(100.),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                art.spawn((
                    ImageNode::new(assets.load(stage.opponent.clone())),
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(249.),
                        height: px(249.),
                        top: px(-10.),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                for (left, size, text, bg, fg) in [
                    (true, 91., face.role.clone(), color, Color::WHITE),
                    (false, 53., format!("{number}/{count}"), ink, gold),
                ] {
                    art.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: if left { px(0.) } else { Val::Auto },
                            right: if left { Val::Auto } else { px(0.) },
                            top: px(0.),
                            width: px(size),
                            padding: UiRect::vertical(px(5.)),
                            ..default()
                        },
                        BackgroundColor(bg),
                        Pickable::IGNORE,
                    ))
                    .with_child(label(&text, 15., fg, true));
                }
            });
            card.spawn((
                Node {
                    width: Val::Percent(100.),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceEvenly,
                    flex_grow: 1.,
                    padding: UiRect::axes(px(7.), px(3.)),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|body| {
                body.spawn(label(&clip.name, 21., ink, true));
                body.spawn(label(&face.joke, 18., ink, false));
            });
            card.spawn((
                Node {
                    width: Val::Percent(100.),
                    min_height: px(54.),
                    flex_shrink: 0.,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(px(7.), px(5.)),
                    border_radius: BorderRadius::all(px(6.)),
                    ..default()
                },
                BackgroundColor(color),
                Pickable::IGNORE,
            ))
            .with_child(label(&face.effect, 15., Color::WHITE, true));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_time_is_independent_of_flight_speed_even_across_frames() {
        for speed_percent in [50, 75, 100, 150] {
            for read_seconds in [1, 2, 3, 5] {
                let mut face = Face {
                    role: String::new(),
                    joke: String::new(),
                    effect: String::new(),
                    age: 0.,
                    waiting: false,
                };
                let timing = Timing {
                    speed_percent,
                    read_seconds: Some(read_seconds),
                };
                let flight = DEAL / timing.rate();
                assert!(!face.advance(flight + 0.1, timing, None));
                assert!((face.age - DEAL - 0.1 / read_seconds as f32).abs() < 1e-5);
                assert!(!face.advance(read_seconds as f32 - 0.11, timing, None));
                assert_eq!(face.focus(), 1.);
                assert!(!face.advance(CLEAR / timing.rate(), timing, None));
                assert!(face.advance(0.02, timing, None));
            }
        }
    }

    #[test]
    fn deal_arrives_from_the_enemy_and_holds_steady_while_reading() {
        let hand = Vec2::new(310., -70.);
        assert_eq!(pose(0., hand, false).translation, Val2::px(hand.x, hand.y));
        assert_eq!(pose(0., hand, true), UiTransform::IDENTITY);
        for age in [DEAL, DEAL + 0.5, DEAL + 1.] {
            assert_eq!(pose(age, hand, false).scale, Vec2::ONE);
            assert_eq!(pose(age, hand, false).translation, Val2::px(0., 0.));
        }
        assert!(pose(READ_END + CLEAR / 2., hand, false).scale.x < 1.);
    }
}
