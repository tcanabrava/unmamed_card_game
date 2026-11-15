//! Playing cards: the card face, free-standing cards and the hand fan.

use crate::prelude::*;

/// Combat role and strength stay visible in the hand and reward browser.
pub(crate) fn card_face(c: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, id: &str) {
    let card = &state.data.cards[id];
    use ht_battle::CardKind::*;
    let marker = match card.battle.kind {
        Attack => "A",
        Defense => "D",
        PowerTrip => "P",
        WebSearch => "W",
    };
    ht_cards_view::card_face(
        c,
        marker,
        &card.battle.power.to_string(),
        INK,
        |k, value, size, color| {
            k.spawn(bold(fonts, value.to_owned(), size, color));
        },
        |body| {
            body.spawn(bold(
                fonts,
                content("card", id, "name", &card.name),
                18.,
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
                        body.spawn(bold(
                            fonts,
                            battle_card_text(card.battle),
                            15.,
                            Color::srgb(0.1, 0.3, 0.4),
                        ));
                        if matches!(state.game.phase, Phase::Encounter(_)) {
                            body.spawn(text(fonts, card_hint(state, card), 12., INK));
                        } else {
                            let utility = if card.kind == CardKind::Help {
                                card.good.as_ref().map(|outcome| {
                                    effects_text(
                                        &outcome
                                            .effects
                                            .iter()
                                            .filter(|effect| {
                                                !matches!(effect, Effect::Resolve { .. })
                                            })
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
                        }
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
    let layout = ht_cards_view::FanLayout {
        viewport: Vec2::new(size.x - RIGHT, size.y),
        card_width: CARD_W,
        radius: FAN_RADIUS,
        peek: CARD_PEEK,
        side_padding: 260.,
        max_spacing: 120.,
    };
    for (i, id) in g.hand.iter().enumerate() {
        let card = &state.data.cards[id];
        let (left, top, angle) = layout.position(i, n);
        let cx = left + CARD_W / 2.;

        let picked = state.picked == Some(i);
        let selected = state.selected.contains(&i);
        let counters = false;
        let playable = card_unavailable(&g.phase, card).is_none();

        let rest = if picked {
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
            UiTransform {
                translation: Val2::px(0.0, -120.0),
                rotation: Rot2::radians(angle * 0.5),
                ..UiTransform::IDENTITY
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
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(pose.left),
                top: Val::Px(pose.top),
                width: Val::Px(CARD_W),
                height: Val::Px(CARD_H),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(if picked || selected || counters {
                    4.0
                } else {
                    2.0
                })),
                border_radius: BorderRadius::all(Val::Px(14.0)),
                overflow: Overflow::clip(),
                ..default()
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
        .with_children(|c| card_face(c, fonts, state, id));
    }

    // When a card is lifted out, say what clicking it again will do.
    if let Some(i) = state.picked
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
