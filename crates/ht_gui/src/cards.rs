//! Playing cards: the card face, free-standing cards and the hand fan.

use crate::prelude::*;

/// Combat role and strength stay visible in the hand and reward browser.
pub(crate) fn card_face(c: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, id: &str) {
    let card = &state.data.cards[id];
    combat_face(c, fonts, card, card.battle, None, |body| {
        let utility = if card.kind == CardKind::Help {
            card.good.as_ref().map(|outcome| {
                effects_text(
                    &outcome
                        .effects
                        .iter()
                        .filter(|effect| !matches!(effect, Effect::Resolve { .. }))
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            })
        } else if card.bus_bonus != 0 {
            Some(msg("effect-bus").arg("amount", signed(card.bus_bonus)))
        } else {
            None
        };
        if let Some(utility) = utility {
            body.spawn(text(
                fonts,
                msg("battle-world-utility").arg("effects", utility),
                12.,
                INK,
            ));
        }
        body.spawn(text(
            fonts,
            content("card", id, "text", &card.text),
            12.,
            Color::srgb(0.25, 0.25, 0.28),
        ));
    });
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Strength {
    first: i32,
    second: Option<i32>,
}

impl Strength {
    fn new(card: ht_battle::Card, mods: &ht_battle::Modifiers) -> Self {
        if card.kind.is_attack() {
            let [first, second] = mods.attack_hits(card);
            Self {
                first: first.unwrap_or_default(),
                second,
            }
        } else {
            Self {
                first: if card.kind == ht_battle::CardKind::Defense {
                    card.guard()
                } else {
                    card.power
                },
                second: None,
            }
        }
    }

    fn boosted(self, card: ht_battle::Card) -> bool {
        card.kind.is_attack()
            && (self.first > card.power || self.second.is_some_and(|n| n > card.power))
    }

    fn amount(self) -> String {
        match self.second {
            Some(extra) => format!("{}+{extra}", self.first),
            None => self.first.to_string(),
        }
    }

    fn effect(self, kind: ht_battle::CardKind) -> UiText {
        use ht_battle::CardKind::*;
        msg(match kind {
            CashIn => "battle-short-cash",
            DoubleStrike => "battle-short-double",
            Attack => "battle-short-strike",
            Expose => "battle-short-expose",
            Defense => "battle-short-defense",
            PowerTrip => "battle-short-grit",
            WebSearch => "battle-short-rush",
        })
        .arg("n", self.first)
        .arg("second", self.second.unwrap_or_default())
    }
}

enum Part {
    Badge(Color),
    Effect,
}

#[derive(Component)]
pub(crate) struct UnusedCardShade;

#[derive(Component)]
pub(crate) struct AttackReadout {
    root: Entity,
    live: Strength,
    shown: Strength,
    part: Part,
}

/// Update both copies of a card's power in place. Rebuilding the fan during
/// rehearsal would reset hover and move the next card out from under the pointer.
pub(crate) fn refresh_rehearsal(
    mut commands: Commands,
    playback: Res<crate::battle_feedback::BattlePlayback>,
    slots: Query<&crate::battle_combo::Slot>,
    mut labels: Query<(
        &mut AttackReadout,
        &mut TranslatedText,
        &mut TextColor,
        &ChildOf,
    )>,
    mut fills: Query<&mut BackgroundColor>,
    mut shades: Query<(&ChildOf, &mut Node), With<UnusedCardShade>>,
) {
    let plan = playback.rehearsal.as_ref();
    for (parent, mut shade) in &mut shades {
        let Ok(slot) = slots.get(parent.parent()) else {
            continue;
        };
        let dim = plan.is_some_and(|p| p.finished() && p.number(slot.index).is_none());
        let display = if dim { Display::Flex } else { Display::None };
        if shade.display != display {
            shade.display = display;
        }
    }
    for (mut label, mut source, mut color, parent) in &mut labels {
        let Ok(slot) = slots.get(label.root) else {
            continue;
        };
        let strength = plan
            .and_then(|plan| plan.before(slot.index))
            .map_or(label.live, |fight| {
                Strength::new(slot.card, &fight.player_state)
            });
        if label.shown == strength {
            continue;
        }
        label.shown = strength;
        source.0 = match label.part {
            Part::Effect => strength.effect(slot.card.kind),
            Part::Badge(ink) => {
                let badge = parent.parent();
                if strength.boosted(slot.card) {
                    commands.entity(badge).insert(crate::battle_art::Primed);
                    color.0 = INK;
                } else {
                    commands.entity(badge).remove::<crate::battle_art::Primed>();
                    if let Ok(mut fill) = fills.get_mut(badge) {
                        fill.0 = ink;
                    }
                    color.0 = Color::WHITE;
                }
                strength.amount().into()
            }
        };
    }
}

pub(crate) fn combat_face(
    c: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    card: &ht_core::data::Card,
    battle: ht_battle::Card,
    compact: Option<(&ht_battle::Modifiers, f32)>,
    extra: impl FnOnce(&mut ChildSpawnerCommands),
) {
    use ht_battle::CardKind::*;
    let (marker, ink) = match battle.kind {
        CashIn => ("€", Color::srgb(0.66, 0.12, 0.32)),
        DoubleStrike => ("×2", Color::srgb(0.76, 0.24, 0.1)),
        Attack => ("A", Color::srgb(0.73, 0.12, 0.13)),
        Expose => ("!", Color::srgb(0.55, 0.14, 0.62)),
        Defense => ("D", Color::srgb(0.05, 0.33, 0.63)),
        PowerTrip => ("↑", Color::srgb(0.06, 0.42, 0.29)),
        WebSearch => ("+", Color::srgb(0.68, 0.31, 0.03)),
    };
    let mut preview = battle;
    if battle.kind == DoubleStrike {
        preview.power *= 2;
    }
    if let Some((mods, width)) = compact {
        let root = c.target_entity();
        let live = Strength::new(battle, mods);
        let readout = |part| AttackReadout {
            root,
            live,
            shown: live,
            part,
        };
        let scale = (width / 205.).clamp(0.76, 1.05);
        let primed = live.boosted(battle);
        c.spawn((
            crate::battle_art::Illustration::new(&card.id, battle.kind),
            ImageNode {
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            Node {
                width: Val::Percent(100.),
                height: Val::Percent(48.),
                flex_shrink: 0.,
                border: UiRect::bottom(Val::Px(3.)),
                ..default()
            },
            BorderColor::all(ink),
            Pickable::IGNORE,
        ))
        .with_children(|art| {
            art.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.),
                    left: Val::Px(0.),
                    padding: UiRect::axes(Val::Px(7. * scale), Val::Px(3.)),
                    ..default()
                },
                BackgroundColor(ink),
                Pickable::IGNORE,
            ))
            .with_child(bold(
                fonts,
                match ht_core::message::battle_twist(battle.twist) {
                    Some((tag, _)) => msg("battle-twisted-role")
                        .arg("role", crate::battle_view::move_label(battle.kind))
                        .arg("twist", tag),
                    None => crate::battle_view::move_label(battle.kind),
                },
                12. * scale,
                Color::WHITE,
            ));
            art.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    // The next card in the fan covers the right edge.
                    left: Val::Px(0.),
                    bottom: Val::Px(0.),
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|row| {
                let mut badge = row.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(8. * scale), Val::Px(2.)),
                        ..default()
                    },
                    BackgroundColor(if primed { GOLD } else { ink }),
                    Pickable::IGNORE,
                ));
                if primed {
                    badge.insert(crate::battle_art::Primed);
                }
                badge.with_children(|label| {
                    let mut amount = label.spawn(bold(
                        fonts,
                        live.amount(),
                        18. * scale,
                        if primed { INK } else { Color::WHITE },
                    ));
                    if battle.kind.is_attack() {
                        amount.insert(readout(Part::Badge(ink)));
                    }
                });
            });
            extra(art);
        });
        c.spawn((
            Node {
                width: Val::Percent(100.),
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceEvenly,
                padding: UiRect {
                    right: Val::Percent(19.),
                    ..UiRect::axes(Val::Px(8. * scale), Val::Px(2.))
                },
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|face| {
            face.spawn(bold(
                fonts,
                content("card", &card.id, "name", &card.name),
                15.5 * scale,
                INK,
            ));
            let mut effect = face.spawn(bold(fonts, live.effect(battle.kind), 12.5 * scale, ink));
            if battle.kind.is_attack() {
                effect.insert(readout(Part::Effect));
            }
        });
        c.spawn((
            UnusedCardShade,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                top: px(0.),
                left: px(0.),
                width: percent(100.),
                height: percent(100.),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.04, 0.13, 0.51)),
            Pickable::IGNORE,
        ));
        return;
    }
    c.spawn((
        Node {
            height: Val::Px(7.),
            width: Val::Percent(100.),
            flex_shrink: 0.,
            ..default()
        },
        BackgroundColor(ink),
        Pickable::IGNORE,
    ));
    ht_cards_view::card_face(
        c,
        marker,
        &preview.power.to_string(),
        ink,
        |k, value, size, color| {
            k.spawn(bold(fonts, value.to_owned(), size, color));
        },
        |body| {
            body.spawn(bold(
                fonts,
                content("card", &card.id, "name", &card.name),
                16.,
                INK,
            ));
            body.spawn(bold(
                fonts,
                msg("battle-card-cost"),
                11.,
                Color::srgb(0.45, 0.4, 0.3),
            ));
            body.spawn((
                ScrollablePanel,
                ScrollPosition::default(),
                Node {
                    flex_grow: 1.,
                    min_height: Val::Px(0.),
                    width: Val::Percent(100.),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
            ))
            .with_children(|scroll| {
                scroll
                    .spawn((
                        Node {
                            width: Val::Percent(100.),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(8.),
                            flex_shrink: 0.,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|body| {
                        body.spawn(bold(fonts, battle_card_text(preview), 15., ink));
                        if let Some((_, rule)) = ht_core::message::battle_twist(battle.twist) {
                            body.spawn(bold(fonts, rule, 13., ink));
                        }
                        extra(body);
                    });
            });
        },
    );
}

pub(crate) fn held_overlay(c: &mut ChildSpawnerCommands, fonts: &Fonts) {
    c.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.),
            height: Val::Percent(100.),
            padding: UiRect::all(Val::Px(14.)),
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.06, 0.07, 0.15, 0.82)),
        Pickable::IGNORE,
    ))
    .with_child(bold(fonts, msg("battle-impounded"), 15., GOLD));
}

/// A free-standing card (e.g. in the draft), not part of the fan.
pub(crate) fn card_widget(
    p: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    id: &str,
    action: UiAction,
) {
    p.spawn((
        Node {
            width: Val::Px(CARD_W),
            height: Val::Px(CARD_H),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(14.0)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(CARD_FACE),
        BorderColor::all(Color::srgb(0.3, 0.3, 0.3)),
        action,
        Hoverable {
            base: CARD_FACE,
            hover: Color::srgb(1.0, 0.98, 0.85),
        },
    ))
    .with_children(|c| card_face(c, fonts, state, id));
}

/// The hand as a fan of playing cards along an arc at the bottom of the map.
pub(crate) fn hand_fan(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    size: Vec2,
    motion: &CardPoses,
    picked_slot: Option<usize>,
) {
    let g = &state.game;
    let n = g.hand.len();
    if n == 0
        || matches!(
            g.phase,
            Phase::GameOver { .. } | Phase::Draft { .. } | Phase::FinalExam(_)
        )
    {
        return;
    }
    let battle = match &g.phase {
        Phase::Encounter(e) => Some(e),
        _ => None,
    };
    let mut hints = battle.map(|enc| {
        let moves: Vec<_> = g
            .hand
            .iter()
            .map(|id| state.data.cards[id].battle)
            .collect();
        let plan: Vec<_> = enc
            .enemy_plan
            .iter()
            .map(|id| state.data.enemy_cards[id].battle)
            .collect();
        crate::battle_combo::follow_ups(&enc.fight, &moves, &plan).into_iter()
    });
    let layout = if battle.is_some() {
        combat_fan(size)
    } else {
        fan_layout(size)
    };
    for (i, id) in g.hand.iter().enumerate() {
        let card = &state.data.cards[id];
        let (left, top, angle) = layout.position(i, n);
        let cx = left + layout.card_width / 2.;

        let picked = picked_slot == Some(i);
        let selected = state.selected.contains(&i);
        let playable = card_unavailable(&g.phase, card).is_none();

        let rest = if picked && battle.is_some() {
            combat_focus(true)
        } else if picked {
            // Lifted out of the fan: straight, centred and fully visible.
            let lift = top + CARD_H / 2. - size.y / 2.;
            UiTransform {
                translation: Val2::px(size.x / 2. - cx, -lift),
                scale: Vec2::splat(1.08),
                rotation: Rot2::IDENTITY,
            }
        } else if selected {
            UiTransform {
                translation: Val2::px(0.0, -32.0),
                rotation: Rot2::radians(angle),
                ..UiTransform::IDENTITY
            }
        } else {
            UiTransform::from_rotation(Rot2::radians(angle))
        };
        let hover = if picked || selected {
            rest
        } else if battle.is_some() {
            combat_focus(false)
        } else {
            fan_hover(angle)
        };
        let z = if picked { 2000 } else { i as i32 };
        let border = if picked || selected {
            GOLD
        } else {
            Color::srgb(0.25, 0.25, 0.25)
        };
        let face = if playable || picked {
            CARD_FACE
        } else {
            Color::srgb(0.80, 0.78, 0.73)
        };

        let key = format!(
            "{}:{}:{}",
            g.seed,
            id,
            g.hand[..i].iter().filter(|other| *other == id).count()
        );
        let pose = motion.0.get(&key).copied().unwrap_or(CardPose {
            left,
            top: size.y + 40.,
            transform: UiTransform::from_rotation(Rot2::radians(angle)),
        });
        let mut item = root.spawn((
            CardTween { key, left, top },
            if battle.is_some() {
                combat_node(&layout, pose.left, pose.top, if picked { 4. } else { 2. })
            } else {
                fan_card_node(
                    pose.left,
                    pose.top,
                    if picked || selected { 4. } else { 2. },
                )
            },
            BackgroundColor(face),
            BorderColor::all(border),
            pose.transform,
            ZIndex(z),
            FanCard {
                rest,
                hover,
                z,
                hovered: false,
            },
            UiAction::Hand(i),
        ));
        if let Some(row) = hints.as_mut().and_then(Iterator::next) {
            item.insert(crate::battle_combo::slot(row, i, card.battle, picked));
        }
        item.with_children(|c| {
            if let Some(enc) = battle {
                combat_face(
                    c,
                    fonts,
                    card,
                    card.battle,
                    Some((&enc.player_state, layout.card_width)),
                    |row| crate::battle_combo::badge(row, fonts, i, layout.card_width),
                );
                if i < enc.locked_slots() {
                    held_overlay(c, fonts);
                }
            } else {
                card_face(c, fonts, state, id)
            }
        });
    }

    // When a card is lifted out, say what clicking it again will do.
    if battle.is_none()
        && let Some(i) = picked_slot
        && let Some(id) = g.hand.get(i)
    {
        let card = &state.data.cards[id];
        let hint = card_hint(state, card);
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(size.x / 2. - 300.0),
                width: Val::Px(600.0),
                bottom: Val::Px(size.y / 2. + CARD_H * 1.08 / 2. + 8.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
            GlobalZIndex(5),
            Pickable::IGNORE,
        ))
        .with_child(bold(fonts, hint, 13.0, GOLD));
    }
}

pub(crate) fn fan_layout(size: Vec2) -> ht_cards_view::FanLayout {
    ht_cards_view::FanLayout {
        viewport: Vec2::new(size.x - RIGHT, size.y),
        card_width: CARD_W,
        radius: FAN_RADIUS * 3.,
        peek: CARD_PEEK,
        side_padding: 250.,
        max_spacing: 202.,
    }
}

pub(crate) fn fan_hover(angle: f32) -> UiTransform {
    UiTransform {
        translation: Val2::px(0., -120.),
        rotation: Rot2::radians(angle * 0.5),
        ..UiTransform::IDENTITY
    }
}

pub(crate) fn fan_card_node(left: f32, top: f32, border: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(CARD_W),
        height: Val::Px(CARD_H),
        flex_direction: FlexDirection::Column,
        border: UiRect::all(Val::Px(border)),
        border_radius: BorderRadius::all(Val::Px(14.)),
        overflow: Overflow::clip(),
        ..default()
    }
}

pub(crate) fn combat_height(size: Vec2) -> f32 {
    (size.y * 0.205).clamp(154., 214.)
}

/// Use the same arc as the map hand, with tighter spacing and enough room for
/// the entire tilted card. Keep the centre fixed as the hand empties.
pub(crate) fn combat_fan(size: Vec2) -> ht_cards_view::FanLayout {
    let height = combat_height(size);
    // Five cards between the draw and discard piles. Extra cards overlap more.
    let available = (size.x - 280.).max(0.);
    let step = 0.88;
    let width = height.min((available / (1. + 4. * step)).max(136.));
    let spacing = width * step;
    let radius = width * 7.5;
    let spread = (available - width).clamp(0., 4. * spacing);
    let angle = spread / (2. * radius);
    let drop = radius * (1. - angle.cos()) + width * angle.sin() * 0.5;
    ht_cards_view::FanLayout {
        viewport: size,
        card_width: width,
        radius,
        peek: height + drop + 6.,
        side_padding: size.x - width - spread,
        max_spacing: spacing,
    }
}

pub(crate) fn combat_focus(picked: bool) -> UiTransform {
    UiTransform {
        translation: Val2::px(0., if picked { -18. } else { -10. }),
        scale: Vec2::splat(1.10),
        ..UiTransform::IDENTITY
    }
}

pub(crate) fn combat_node(
    layout: &ht_cards_view::FanLayout,
    left: f32,
    top: f32,
    border: f32,
) -> Node {
    Node {
        width: Val::Px(layout.card_width),
        height: Val::Px(combat_height(layout.viewport)),
        border_radius: BorderRadius::all(Val::Px(10.)),
        ..fan_card_node(left, top, border)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battle_fan_keeps_the_arc_clear_of_piles_and_controls() {
        for size in [
            Vec2::new(960., 700.),
            Vec2::new(1280., 720.),
            Vec2::new(1440., 900.),
            Vec2::new(1920., 1080.),
        ] {
            let fan = combat_fan(size);
            let w = fan.card_width;
            let h = combat_height(size);
            let (left, top, tilt) = fan.position(0, 5);
            let (right, _, other) = fan.position(4, 5);
            let (center, peak, angle) = fan.position(2, 5);
            assert!(tilt < -0.15 && top > peak && other == -tilt);
            assert!((left + right + w - size.x).abs() < 0.01);
            assert_eq!(angle, 0.);
            assert_eq!(fan.position(0, 1), (center, peak, angle));
            assert!(fan.position(1, 5).0 < left + w);
            for n in 1..=8 {
                for i in 0..n {
                    let (x, y, angle) = fan.position(i, n);
                    let half_width = (w * angle.cos() + h * angle.sin().abs()) / 2.;
                    let half_height = (h * angle.cos() + w * angle.sin().abs()) / 2.;
                    assert!(x + w / 2. - half_width > 120.);
                    assert!(x + w / 2. + half_width < size.x - 120.);
                    assert!(y + h / 2. + half_height < size.y);
                    assert!(y + h / 2. - half_height > peak - 30.);
                }
            }
        }
    }
}
