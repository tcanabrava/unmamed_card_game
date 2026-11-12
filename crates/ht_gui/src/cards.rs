//! Playing cards: the card face, free-standing cards and the hand fan.

use crate::prelude::*;

/// Suit, corner index and suit colour of a card.
pub(crate) fn card_index(card: &ht_core::data::Card) -> (&'static str, String, Color) {
    match card.kind {
        CardKind::Action => ("♠", card.difficulty.to_string(), INK),
        CardKind::Help => ("♥", "♥".into(), Color::srgb(0.80, 0.12, 0.15)),
        CardKind::Modifier => {
            let n = if card.roll_bonus != 0 {
                card.roll_bonus
            } else {
                card.bus_bonus
            };
            ("♦", format!("{n:+}"), Color::srgb(0.75, 0.15, 0.30))
        }
    }
}

/// The face of one playing card, filling its parent node.
pub(crate) fn card_face(c: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, id: &str) {
    let card = &state.data.cards[id];
    let (suit, index, suit_color) = card_index(card);
    let kind_line = match card.kind {
        CardKind::Action => msg("card-kind-action").arg("difficulty", card.difficulty),
        CardKind::Help => msg("card-kind-help"),
        CardKind::Modifier => msg(match (card.roll_bonus, card.bus_bonus) {
            (_, 0) => "card-kind-modifier-roll",
            (0, _) => "card-kind-modifier-movement",
            _ => "card-kind-modifier",
        })
        .arg("roll", signed(card.roll_bonus))
        .arg("movement", signed(card.bus_bonus)),
    };
    // Corner indices, like a real playing card: top-left, and bottom-right
    // upside down.
    let corner = |top: bool| Node {
        position_type: PositionType::Absolute,
        top: if top { Val::Px(8.0) } else { Val::Auto },
        left: if top { Val::Px(6.0) } else { Val::Auto },
        bottom: if top { Val::Auto } else { Val::Px(8.0) },
        right: if top { Val::Auto } else { Val::Px(6.0) },
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        width: Val::Px(34.0),
        ..default()
    };
    for top in [true, false] {
        let rot = UiTransform::from_rotation(Rot2::degrees(if top { 0.0 } else { 180.0 }));
        c.spawn((corner(top), rot, Pickable::IGNORE))
            .with_children(|k| {
                k.spawn(bold(fonts, index.clone(), 20.0, suit_color));
                k.spawn(bold(fonts, suit, 18.0, suit_color));
            });
    }
    c.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            min_height: Val::Px(0.),
            margin: UiRect {
                left: Val::Px(38.0),
                right: Val::Px(30.0),
                top: Val::Px(12.0),
                bottom: Val::Px(12.0),
            },
            row_gap: Val::Px(6.0),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|b| {
        b.spawn(bold(
            fonts,
            content("card", id, "name", card.name.clone()),
            18.0,
            INK,
        ));
        b.spawn(bold(fonts, kind_line, 11.0, Color::srgb(0.45, 0.40, 0.30)));
        // Keep the title/type visible; long prose and counter lists stay readable inside the card.
        b.spawn((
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
                        row_gap: Val::Px(6.),
                        flex_shrink: 0.,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|b| {
                    b.spawn(text(
                        fonts,
                        content("card", id, "text", card.text.clone()),
                        13.0,
                        Color::srgb(0.25, 0.25, 0.28),
                    ));
                    let green = Color::srgb(0.10, 0.45, 0.15);
                    let red = Color::srgb(0.65, 0.12, 0.10);
                    if let Some(g) = &card.good {
                        b.spawn(text(
                            fonts,
                            msg(if card.kind == CardKind::Help {
                                "card-help-outcome"
                            } else {
                                "card-success-outcome"
                            })
                            .arg("text", content("card", id, "good", g.text.clone())),
                            12.,
                            green,
                        ));
                        b.spawn(bold(fonts, effects_text(&g.effects), 12., green));
                    }
                    if let Some(bad) = &card.bad {
                        b.spawn(text(
                            fonts,
                            msg("card-failure-outcome")
                                .arg("text", content("card", id, "bad", bad.text.clone())),
                            12.,
                            red,
                        ));
                        b.spawn(bold(fonts, effects_text(&bad.effects), 12., red));
                    }
                    if !card.counters.is_empty() {
                        let names = text_list(card.counters.iter().filter_map(|key| {
                            state
                                .data
                                .enemy_cards
                                .get(key)
                                .map(|c| content("intent", key, "name", c.name.clone()))
                        }));
                        b.spawn(bold(
                            fonts,
                            msg("card-counters")
                                .arg("intents", names)
                                .arg("bonus", signed(state.data.config.counter_bonus)),
                            12.,
                            Color::srgb(0.65, 0.45, 0.),
                        ));
                    }
                });
        });
    });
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
    let intent = match &g.phase {
        Phase::Encounter(enc) => Some(enc.intent.clone()),
        _ => None,
    };
    let area_w = size.x - RIGHT;
    let centre_x = area_w / 2.0;
    let spacing = if n > 1 {
        ((area_w - CARD_W - 260.0) / (n - 1) as f32).min(120.0)
    } else {
        0.0
    };
    let step = spacing / FAN_RADIUS;
    let mid = (n as f32 - 1.0) / 2.0;
    let rest_top = size.y - CARD_PEEK;

    for (i, id) in g.hand.iter().enumerate() {
        let card = &state.data.cards[id];
        let angle = (i as f32 - mid) * step;
        // Position on the arc (centre of the card).
        let cx = centre_x + FAN_RADIUS * angle.sin();
        let drop = FAN_RADIUS * (1.0 - angle.cos());
        let left = cx - CARD_W / 2.0;
        let top = rest_top + drop;

        let picked = state.picked == Some(i);
        let selected = state.selected.contains(&i);
        let counters = intent.as_ref().is_some_and(|it| card.counters.contains(it));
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
