//! Exploration plays are cosmetic. Measure what actually changed on the
//! accepted play, without predicting draws or looking into a face-down deck.
use crate::prelude::*;

#[derive(Component)]
pub(crate) struct Meter(pub &'static str);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Target {
    Stat(&'static str),
    Move,
    Draw,
    Peek,
    Discard,
}

#[derive(Resource)]
pub(crate) struct MapPlay {
    id: String,
    key: String,
    retained: Vec<String>,
    changes: Vec<(Target, i32)>,
}

pub(crate) fn dispatch(commands: &mut Commands, state: &mut UiState, action: UiAction) {
    let Some(i) = state.picked.filter(|&i| {
        matches!(state.game.phase, Phase::Bus)
            && (matches!(action, UiAction::PlayPicked)
                || matches!(action, UiAction::Hand(j) if j == i))
            && i < state.game.hand.len()
    }) else {
        state.dispatch(action);
        return;
    };
    let game = &state.game;
    let before = game.student.clone();
    let mut play = MapPlay {
        id: game.hand[i].clone(),
        key: fan_key(game, i),
        retained: (0..game.hand.len())
            .filter(|&j| j != i)
            .map(|j| fan_key(game, j))
            .collect(),
        changes: vec![],
    };
    if !state.dispatch(action) || !matches!(state.game.phase, Phase::Bus) {
        return;
    }
    let game = &state.game;
    let after = &game.student;
    play.changes.extend(
        [
            (Target::Stat("money"), after.money - before.money),
            (Target::Stat("grades"), after.grades - before.grades),
            (Target::Stat("social"), after.social - before.social),
            (Target::Move, after.bus_bonus - before.bus_bonus),
            (
                Target::Draw,
                game.hand.len().saturating_sub(play.retained.len()) as i32,
            ),
        ]
        .into_iter()
        .filter(|&(_, n)| n != 0),
    );
    // A second peek preserves the larger grant until a card is drawn.
    if state.data.cards[&play.id]
        .good
        .iter()
        .flat_map(|g| &g.effects)
        .any(|e| matches!(e, Effect::Peek { .. }))
    {
        play.changes
            .push((Target::Peek, game.revealed_draw_cards().len() as i32));
    }
    commands.insert_resource(play);
}

const TAG: Vec2 = Vec2::new(92., 36.);
const MINT: Color = Color::srgb(0.31, 0.97, 0.79);

#[derive(Component)]
pub(crate) struct Flight {
    target: Target,
    start: Vec2,
    age: f32,
    sprite: Sprite,
}

enum Sprite {
    Card(UiTransform),
    Tag,
    Spark(u8),
}

impl MapPlay {
    /// Keep surviving duplicates in their own slots. A replacement with the
    /// same ID still comes from Draw, even if the whole hand looks identical.
    fn arrange(
        &self,
        poses: &mut CardPoses,
        game: &Game,
        size: Vec2,
        reduced: bool,
    ) -> Option<CardPose> {
        let mut old = std::mem::take(&mut poses.0);
        let half = Vec2::new(combat_fan(size).card_width, combat_height(size)) * 0.5;
        for i in 0..game.hand.len() {
            let pose = if let Some(key) = self.retained.get(i) {
                old.remove(key)
            } else {
                let origin = pile_center(size, PileView::Draw) - half;
                let (left, top, angle) =
                    crate::cards::hand_layout(size, &game.phase).position(i, game.hand.len());
                Some(if reduced {
                    CardPose {
                        left,
                        top,
                        transform: UiTransform::from_rotation(Rot2::radians(angle)),
                    }
                } else {
                    CardPose {
                        left: origin.x,
                        top: origin.y,
                        transform: UiTransform {
                            scale: Vec2::splat(0.48),
                            rotation: Rot2::degrees(-18.),
                            ..default()
                        },
                    }
                })
            };
            if let Some(pose) = pose {
                poses.0.insert(fan_key(game, i), pose);
            }
        }
        old.remove(&self.key)
    }

    pub fn show(
        &self,
        commands: &mut Commands,
        state: &UiState,
        fonts: &Fonts,
        assets: &AssetServer,
        poses: &mut CardPoses,
        size: Vec2,
        reduced: bool,
    ) {
        let width = combat_fan(size).card_width;
        let mut start = Vec2::new(size.x * 0.5, size.y - combat_height(size));
        if let Some(pose) = self.arrange(poses, &state.game, size, reduced)
            && !reduced
        {
            start = Vec2::new(pose.left, pose.top) + Vec2::new(width, combat_height(size)) * 0.5;
            if let Val::Px(y) = pose.transform.translation.y {
                start.y += y;
            }
            let card = spawn_exit(
                commands,
                fonts,
                &state.data.cards[&self.id],
                &pose,
                size,
                CardView::Map { ready: true, width },
            );
            commands.entity(card).insert(Flight {
                target: Target::Discard,
                start,
                age: 0.,
                sprite: Sprite::Card(pose.transform),
            });
        }
        for (index, &(target, amount)) in self.changes.iter().enumerate() {
            // The die itself keeps the cumulative bonus visible until the roll.
            if reduced && target == Target::Move {
                continue;
            }
            let color = match target {
                _ if amount < 0 => BAD,
                Target::Stat("money") => GOLD,
                Target::Stat("social") => Color::srgb(1., 0.50, 0.71),
                Target::Stat(_) => Color::srgb(0.55, 0.84, 1.),
                _ => MINT,
            };
            let label = match target {
                Target::Peek => msg("card-map-peek").arg("count", amount),
                Target::Draw => msg("effect-draw").arg("count", amount),
                _ => signed(amount),
            };
            let flight = |sprite| Flight {
                target,
                start,
                age: -(index as f32) * 0.065,
                sprite,
            };
            commands
                .spawn((
                    flight(Sprite::Tag),
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(TAG.x),
                        height: px(TAG.y),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(2.)),
                        border_radius: BorderRadius::all(px(6.)),
                        column_gap: px(5.),
                        ..default()
                    },
                    BorderColor::all(color),
                    BackgroundColor(PANEL),
                    BoxShadow::new(color.with_alpha(0.35), px(0.), px(0.), px(1.), px(10.)),
                    Pickable::IGNORE,
                    GlobalZIndex(62),
                ))
                .with_children(|row| {
                    let icon = match target {
                        Target::Stat(icon) => Some(icon),
                        Target::Move => Some("dice"),
                        _ => None,
                    };
                    if let Some(icon) = icon {
                        row.spawn((
                            ImageNode::new(assets.load(format!("ui/icons/{icon}.png"))),
                            Node {
                                width: px(21.),
                                height: px(21.),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                    }
                    row.spawn(bold(fonts, label, 16., color));
                });
            if !reduced {
                for n in 0..7 {
                    commands.spawn((
                        flight(Sprite::Spark(n)),
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(7.),
                            height: px(7.),
                            ..default()
                        },
                        BackgroundColor(color),
                        Pickable::IGNORE,
                        GlobalZIndex(61),
                    ));
                }
            }
        }
    }
}

pub(crate) fn animate(
    mut commands: Commands,
    time: Res<Time>,
    window: Single<&Window>,
    state: Res<UiState>,
    options: Res<crate::battle_options::BattleOptions>,
    reduced: Res<ht_battle_view::ReducedMotion>,
    meters: Query<(&Meter, &ComputedNode, &UiGlobalTransform)>,
    mut flights: Query<(Entity, &mut Flight, &mut Node, &mut UiTransform)>,
) {
    let size = Vec2::new(window.width(), window.height());
    let rate = options.timing.rate();
    for (entity, mut flight, mut node, mut transform) in &mut flights {
        flight.age += time.delta_secs() * rate;
        let age = flight.age;
        let duration = match flight.sprite {
            Sprite::Card(_) => 0.42,
            Sprite::Spark(_) => 0.64,
            Sprite::Tag if flight.target == Target::Move => 0.4,
            Sprite::Tag => 1.22,
        };
        if !matches!(state.game.phase, Phase::Bus)
            || age >= duration
            || (reduced.0
                && (flight.target == Target::Move || !matches!(flight.sprite, Sprite::Tag)))
        {
            commands.entity(entity).despawn();
            continue;
        }
        let end = match flight.target {
            Target::Discard => pile_center(size, PileView::Discard),
            Target::Draw | Target::Peek => pile_center(size, PileView::Draw) - Vec2::Y * 95.,
            Target::Stat(_) | Target::Move => {
                let name = match flight.target {
                    Target::Stat(name) => name,
                    _ => "bus",
                };
                // Layout of a newly built header is available on the following frame.
                let anchor = meters
                    .iter()
                    .find(|(meter, node, _)| meter.0 == name && !node.is_empty())
                    .map(|(_, node, tf)| ui_bounds(node, tf).center());
                let Some(anchor) = anchor else {
                    transform.scale = Vec2::ZERO;
                    continue;
                };
                if flight.target == Target::Move {
                    anchor
                } else {
                    Vec2::new(anchor.x, TOP + 62.)
                }
            }
        };
        let path = |t: f32| {
            let t = t.clamp(0., 1.);
            flight.start.lerp(end, t * t * (3. - 2. * t)) - Vec2::Y * (4. * t * (1. - t) * 88.)
        };
        let pos = match flight.sprite {
            Sprite::Card(initial) => {
                let t = age / duration;
                transform.translation = default();
                transform.rotation = initial.rotation.slerp(Rot2::degrees(12.), t);
                transform.scale = initial.scale.lerp(Vec2::splat(0.18), t);
                path(t) - Vec2::new(combat_fan(size).card_width, combat_height(size)) * 0.5
            }
            Sprite::Tag => {
                let t = if reduced.0 { 1. } else { age / 0.4 };
                let scale = if reduced.0 {
                    1.
                } else if flight.target == Target::Move {
                    (t * 3.).clamp(0., 1.) * ((1. - t) * 4.).min(1.)
                } else {
                    (t * 3.).clamp(0., 1.) * ((duration - age) * 6.).min(1.)
                        + 0.15 * (1. - (t - 1.).abs() * 4.).max(0.)
                };
                transform.scale = Vec2::splat(scale);
                path(t) - TAG * 0.5
            }
            Sprite::Spark(n) => {
                let t = (age - 0.018 * n as f32) / 0.4;
                let burst = ((age - 0.4) / 0.24).clamp(0., 1.);
                let angle = std::f32::consts::TAU * n as f32 / 7.;
                let ray = Vec2::from_angle(angle) * Vec2::new(62., 33.);
                transform.scale = Vec2::splat((t * 4.).clamp(0., 1.) * (1. - burst));
                transform.rotation = Rot2::radians(angle + t * 4.);
                path(t) + ray * (0.13 + burst)
            }
        };
        node.left = px(pos.x);
        node.top = px(pos.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(ids: &[&str]) -> UiState {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data.clone(), 1867);
        game.hand = ids.iter().map(|s| s.to_string()).collect();
        crate::playtest::state_for(game)
    }

    fn perform(state: &mut UiState, action: UiAction) -> Option<MapPlay> {
        let mut world = World::new();
        dispatch(&mut world.commands(), state, action);
        world.flush();
        world.remove_resource::<MapPlay>()
    }

    #[test]
    fn only_accepted_map_plays_emit_effects() {
        let mut state = setup(&["polite_excuse", "group_chat_support", "secondhand_bike"]);
        state.game.student.social = 9;
        assert!(perform(&mut state, UiAction::Hand(0)).is_none());
        assert!(perform(&mut state, UiAction::PlayPicked).is_none());
        assert!(perform(&mut state, UiAction::Hand(1)).is_none());
        let social = perform(&mut state, UiAction::Hand(1)).unwrap();
        assert_eq!(social.changes, [(Target::Stat("social"), 1)]);
        state.game.student.bus_bonus = 2;
        state.dispatch(UiAction::Hand(1));
        let travel = perform(&mut state, UiAction::PlayPicked).unwrap();
        assert_eq!(
            travel.changes,
            [(Target::Stat("money"), -20), (Target::Move, 3)]
        );
        assert_eq!(state.game.student.bus_bonus, 5);
    }

    #[test]
    fn peek_uses_the_visible_grant_and_draw_counts_only_new_cards() {
        let mut state = setup(&["been_there_before", "peer_mentor", "spare_charger"]);
        for id in ["been_there_before", "peer_mentor"] {
            state.dispatch(UiAction::Hand(0));
            let peek = perform(&mut state, UiAction::PlayPicked).unwrap();
            assert_eq!(peek.id, id);
            assert_eq!(peek.changes, [(Target::Peek, 3)]);
        }
        state
            .game
            .hand
            .resize(state.data.config.hand_max, "polite_excuse".into());
        state.dispatch(UiAction::Hand(0));
        let draw = perform(&mut state, UiAction::PlayPicked).unwrap();
        assert_eq!(draw.changes, [(Target::Draw, 1)]);
        assert!(state.game.revealed_draw_cards().is_empty());
    }

    #[test]
    fn playing_the_first_duplicate_and_redrawing_it_preserves_the_other_copy() {
        let mut state = setup(&["erasmus_friend", "erasmus_friend"]);
        state.game.deck.draw.push("erasmus_friend".into());
        let mut poses = CardPoses::default();
        for i in 0..2 {
            poses.0.insert(
                fan_key(&state.game, i),
                CardPose {
                    left: 300. + 200. * i as f32,
                    top: 600.,
                    transform: default(),
                },
            );
        }
        let hand = state.game.hand.clone();
        state.dispatch(UiAction::Hand(0));
        let play = perform(&mut state, UiAction::PlayPicked).unwrap();
        assert_eq!(state.game.hand, hand);
        assert!(state.picked.is_none());
        let size = Vec2::new(1200., 760.);
        let played = play.arrange(&mut poses, &state.game, size, false).unwrap();
        assert_eq!(played.left, 300.);
        assert_eq!(poses.0[&fan_key(&state.game, 0)].left, 500.);
        let drawn = poses.0[&fan_key(&state.game, 1)];
        assert_eq!(
            drawn.left + combat_fan(size).card_width * 0.5,
            pile_center(size, PileView::Draw).x
        );
    }
}
