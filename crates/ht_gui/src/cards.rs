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
        let [first, second] = mods.attack_hits(battle);
        let value = if battle.kind.is_attack() {
            first.unwrap_or_default()
        } else {
            battle.power
        };
        let effect = msg(match battle.kind {
            CashIn => "battle-short-cash",
            DoubleStrike => "battle-short-double",
            Attack => "battle-short-strike",
            Expose => "battle-short-expose",
            Defense => "battle-short-defense",
            PowerTrip => "battle-short-grit",
            WebSearch => "battle-short-rush",
        })
        .arg("n", value)
        .arg("second", second.unwrap_or_default());
        let scale = (width / 205.).clamp(0.76, 1.05);
        let primed = battle.kind.is_attack() && value > battle.power;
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
                crate::battle_view::move_label(battle.kind),
                12. * scale,
                Color::WHITE,
            ));
            let amount = if let Some(extra) = second {
                format!("{value}+{extra}")
            } else {
                value.to_string()
            };
            let mut badge = art.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(0.),
                    bottom: Val::Px(0.),
                    padding: UiRect::axes(Val::Px(8. * scale), Val::Px(2.)),
                    ..default()
                },
                BackgroundColor(if primed { GOLD } else { ink }),
                Pickable::IGNORE,
            ));
            if primed {
                badge.insert(crate::battle_art::Primed);
            }
            badge.with_child(bold(
                fonts,
                amount,
                18. * scale,
                if primed { INK } else { Color::WHITE },
            ));
        });
        c.spawn((
            Node {
                width: Val::Percent(100.),
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceEvenly,
                padding: UiRect::axes(Val::Px(8. * scale), Val::Px(2.)),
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
            face.spawn(bold(fonts, effect, 12.5 * scale, ink));
        });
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
                        extra(body);
                    });
            });
        },
    );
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
    let layout = fan_layout(size);
    let battle = match &g.phase {
        Phase::Encounter(e) => Some(e),
        _ => None,
    };
    for (i, id) in g.hand.iter().enumerate() {
        let card = &state.data.cards[id];
        let (left, top, angle) = if battle.is_some() {
            let (left, top, _) = combat_slot(size, i, n);
            (left, top, 0.)
        } else {
            layout.position(i, n)
        };
        let cx = left + CARD_W / 2.;

        let picked = state.picked == Some(i);
        let selected = state.selected.contains(&i);
        let counters = false;
        let playable = card_unavailable(&g.phase, card).is_none();

        let rest = if picked && battle.is_some() {
            UiTransform::from_translation(Val2::px(0., -13.))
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
        } else {
            if battle.is_some() {
                combat_hover()
            } else {
                fan_hover(angle)
            }
        };
        let z = if picked { 2000 } else { i as i32 };
        let border = if picked || selected {
            GOLD
        } else if counters {
            GOOD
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
        root.spawn((
            CardTween { key, left, top },
            if battle.is_some() {
                combat_node(size, n, pose.left, pose.top, if picked { 4. } else { 2. })
            } else {
                fan_card_node(
                    pose.left,
                    pose.top,
                    if picked || selected || counters {
                        4.
                    } else {
                        2.
                    },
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
        ))
        .with_children(|c| {
            if let Some(enc) = battle {
                combat_face(
                    c,
                    fonts,
                    card,
                    card.battle,
                    Some((&enc.player_state, combat_slot(size, i, n).2)),
                    |_| {},
                );
            } else {
                card_face(c, fonts, state, id)
            }
        });
    }

    // When a card is lifted out, say what clicking it again will do.
    if battle.is_none()
        && let Some(i) = state.picked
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
    (size.y * 0.215).clamp(156., 212.)
}
pub(crate) fn combat_slot(size: Vec2, i: usize, n: usize) -> (f32, f32, f32) {
    let gap = 10.;
    let available = (size.x - 255.).max(150.);
    let width = ((available + gap) / n.max(1) as f32 - gap).clamp(132., 235.);
    let step = ((available - width) / n.saturating_sub(1).max(1) as f32).min(width + gap);
    let left = (size.x - width) / 2. + step * (i as f32 - n.saturating_sub(1) as f32 * 0.5);
    (left, size.y - combat_height(size) - 12., width)
}
pub(crate) fn combat_hover() -> UiTransform {
    UiTransform::from_translation(Val2::px(0., -9.))
}
pub(crate) fn combat_node(size: Vec2, n: usize, left: f32, top: f32, border: f32) -> Node {
    Node {
        width: Val::Px(combat_slot(size, 0, n).2),
        height: Val::Px(combat_height(size)),
        border_radius: BorderRadius::all(Val::Px(6.)),
        ..fan_card_node(left, top, border)
    }
}
