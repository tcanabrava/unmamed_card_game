//! Read-only cards share the hand's arc and artwork, but never participate
//! in its pose cache, targeting, rehearsal or gameplay input.
use super::*;
use bevy::picking::hover::Hovered;

const STAGE: f32 = 466.;
const HEIGHT: f32 = 366.;
const MINT: Color = Color::srgb(0.37, 0.96, 0.84);

fn window_range(width: f32, count: usize, selected: usize) -> std::ops::Range<usize> {
    let capacity = if width >= 1060. {
        5
    } else if width >= 695. {
        3
    } else {
        1
    };
    let n = count.min(capacity);
    let start = selected.saturating_sub(n / 2).min(count - n);
    start..start + n
}

// Reserve a full-width slot for the lifted card. Its neighbours spread
// toward the edges so their first lines remain readable even in a full fan.
fn position(width: f32, count: usize, slot: usize, selected: usize) -> Pose {
    let focus_space = CARD_W + 36.;
    let spacing = ((width - focus_space - 16.) / count.saturating_sub(1).max(1) as f32).min(248.);
    let layout = ht_cards_view::FanLayout {
        viewport: Vec2::new(width, STAGE),
        card_width: CARD_W,
        radius: 2550.,
        peek: (STAGE + HEIGHT) / 2. - 10.,
        side_padding: 0.,
        max_spacing: spacing,
    };
    let (x, y, angle) = layout.position(slot, count);
    if slot == selected {
        return Pose {
            offset: Vec2::new(x, 32.),
            scale: 1.04,
            angle: 0.,
        };
    }
    let spread = (focus_space - spacing) * 0.5;
    Pose {
        offset: Vec2::new(x + if slot < selected { -spread } else { spread }, y),
        scale: ((spacing - 19.) / CARD_W).min(0.92),
        angle,
    }
}

fn control(
    row: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: impl Into<UiText>,
    action: Option<PileAction>,
    accent: Option<Color>,
) {
    let base = accent.unwrap_or(BUTTON);
    let mut button = row.spawn((
        Node {
            padding: UiRect::axes(px(18.), px(10.)),
            border_radius: BorderRadius::all(px(7.)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            min_width: px(56.),
            ..default()
        },
        BackgroundColor(base),
    ));
    if let Some(action) = action {
        button.insert((
            action,
            Hoverable {
                base,
                hover: BUTTON_HOVER,
            },
        ));
    }
    button.with_child(bold(
        fonts,
        label,
        16.,
        if accent.is_some() {
            INK
        } else if action.is_none() {
            DIM
        } else {
            TEXT
        },
    ));
}

pub(super) fn show(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    viewport: Vec2,
    pile: PileView,
    selected: usize,
) {
    let game = &state.game;
    let cards = readable_cards(game, pile);
    let accent = if pile == PileView::Draw { MINT } else { GOLD };
    let scale = (viewport.y / 640.).min(viewport.x / 550.).clamp(0.1, 1.05);
    let width = (viewport.x / scale - 40.).clamp(510., 1400.);
    let row = || Node {
        column_gap: px(12.),
        align_items: AlignItems::Center,
        ..default()
    };
    root.spawn((
        Node {
            width: px(width),
            flex_shrink: 0.,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(12.),
            ..default()
        },
        UiTransform::from_scale(Vec2::splat(scale)),
    ))
    .with_children(|panel| {
        panel.spawn(row()).with_children(|tabs| {
            for (tab, id, count) in [
                (PileView::Draw, "pile-draw-title", game.deck.draw.len()),
                (
                    PileView::Discard,
                    "pile-discard-title",
                    game.deck.discard.len(),
                ),
            ] {
                if tab == PileView::Discard {
                    tabs.spawn(text(fonts, "Tab", 12., DIM));
                }
                control(
                    tabs,
                    fonts,
                    msg(id).arg("count", count),
                    (tab != pile).then_some(PileAction::Open(tab)),
                    (tab == pile).then_some(accent),
                );
            }
        });
        let subtitle = match (pile, cards.is_empty()) {
            (PileView::Draw, true) if game.deck.draw.is_empty() => msg("ui-empty"),
            (PileView::Draw, true) => msg("ui-face-down-play-a-peek-card-to-see-what-s-coming"),
            (PileView::Draw, false) => msg("pile-revealed").arg("count", cards.len()),
            (PileView::Discard, true) => msg("ui-nothing-discarded-yet"),
            (PileView::Discard, false) => msg("pile-newest"),
        };
        panel.spawn(text(fonts, subtitle, 15., TEXT));
        panel
            .spawn(Node {
                width: px(width),
                height: px(STAGE),
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|table| {
                if cards.is_empty() {
                    back(
                        table,
                        fonts,
                        pile == PileView::Draw && !game.deck.draw.is_empty(),
                    );
                    return;
                }
                let range = window_range(width, cards.len(), selected);
                let n = range.len();
                let focus = selected - range.start;
                for (slot, i) in range.enumerate() {
                    let focused = i == selected;
                    let pose = position(width, n, slot, focus);
                    let z = 10 - i.abs_diff(selected) as i32;
                    let card = DisplayCard {
                        pile,
                        index: i,
                        pose,
                        focused,
                    };
                    slot_card(table, fonts, state, cards[i], card, z, accent);
                }
            });
        panel.spawn(row()).with_children(|buttons| {
            if cards.len() > 1 {
                control(
                    buttons,
                    fonts,
                    "←",
                    selected.checked_sub(1).map(PileAction::Select),
                    None,
                );
                buttons.spawn(bold(
                    fonts,
                    msg("pile-position")
                        .arg("current", selected + 1)
                        .arg("count", cards.len()),
                    16.,
                    accent,
                ));
                control(
                    buttons,
                    fonts,
                    "→",
                    (selected + 1 < cards.len()).then_some(PileAction::Select(selected + 1)),
                    None,
                );
            }
            control(
                buttons,
                fonts,
                msg("ui-back-to-the-table-esc"),
                Some(PileAction::Close),
                None,
            );
        });
    });
}

fn slot_card(
    table: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    id: &str,
    card: DisplayCard,
    z: i32,
    accent: Color,
) {
    let i = card.index;
    let focused = card.focused;
    table
        .spawn((
            card,
            PileAction::Select(i),
            Hovered::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(0.),
                top: px(0.),
                width: px(CARD_W),
                height: px(HEIGHT),
                ..default()
            },
            ZIndex(z),
        ))
        .with_children(|outer| {
            let trim = if focused {
                accent
            } else {
                Color::srgb(0.38, 0.36, 0.46)
            };
            outer
                .spawn((
                    Node {
                        width: percent(100.),
                        height: percent(100.),
                        flex_direction: FlexDirection::Column,
                        border_radius: BorderRadius::all(px(14.)),
                        border: UiRect::all(px(3.)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(CARD_FACE),
                    BorderColor::all(trim),
                    BoxShadow::new(
                        if focused {
                            accent.with_alpha(0.44)
                        } else {
                            Color::BLACK
                        },
                        px(0.),
                        px(5.),
                        px(2.),
                        px(if focused { 27. } else { 14. }),
                    ),
                ))
                .with_children(|face| card_face(face, fonts, state, id));
            outer
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: px(-21.),
                        left: px(CARD_W / 2. - 20.),
                        width: px(40.),
                        height: px(23.),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border_radius: BorderRadius::top(px(7.)),
                        ..default()
                    },
                    BackgroundColor(trim),
                    Pickable::IGNORE,
                ))
                .with_child(bold(
                    fonts,
                    (i + 1).to_string(),
                    15.,
                    if focused { INK } else { Color::WHITE },
                ));
        });
}

fn back(table: &mut ChildSpawnerCommands, fonts: &Fonts, hidden: bool) {
    let trim = if hidden { GOLD } else { BUTTON_HOVER };
    table
        .spawn((
            Node {
                width: px(CARD_W),
                height: px(HEIGHT),
                border: UiRect::all(px(3.)),
                padding: UiRect::all(px(10.)),
                border_radius: BorderRadius::all(px(14.)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.065, 0.10, 0.17)),
            BorderColor::all(trim),
        ))
        .with_children(|card| {
            card.spawn((
                Node {
                    width: percent(100.),
                    height: percent(100.),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceEvenly,
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(px(1.)),
                    border_radius: BorderRadius::all(px(6.)),
                    ..default()
                },
                BorderColor::all(trim),
            ))
            .with_children(|face| {
                face.spawn(bold(fonts, "◆  ◆  ◆", 13., trim));
                face.spawn(bold(fonts, if hidden { "?" } else { "—" }, 72., trim));
                face.spawn(bold(fonts, "◆  ◆  ◆", 13., trim));
            });
        });
}

#[derive(Clone, Copy)]
pub(crate) struct Pose {
    offset: Vec2,
    scale: f32,
    angle: f32,
}

#[derive(Component)]
pub(crate) struct DisplayCard {
    pile: PileView,
    index: usize,
    pose: Pose,
    focused: bool,
}

pub(crate) fn animate_pile(
    mut cards: Query<(&DisplayCard, &Hovered, &mut UiTransform)>,
    time: Res<Time>,
    reduced: Res<ht_battle_view::ReducedMotion>,
    options: Res<crate::battle_options::BattleOptions>,
    mut last: Local<Vec<(PileView, usize, Pose)>>,
) {
    let fraction = 1. - (-21. * time.delta_secs() * options.timing.rate()).exp();
    if cards.is_empty() {
        last.clear();
        return;
    }
    let mut next = Vec::with_capacity(cards.iter().len());
    for (card, hover, mut tf) in &mut cards {
        let mut pose = card.pose;
        if !reduced.0 {
            if hover.0 && !card.focused {
                pose.offset.y -= 13.;
            }
            let before = last
                .iter()
                .find(|(pile, index, _)| *pile == card.pile && *index == card.index)
                .map(|&(_, _, pose)| pose)
                .unwrap_or(Pose {
                    offset: pose.offset + Vec2::Y * 35.,
                    scale: 0.84,
                    angle: pose.angle,
                });
            pose.offset = before.offset.lerp(pose.offset, fraction);
            pose.angle = before.angle.lerp(pose.angle, fraction);
            pose.scale = before.scale.lerp(pose.scale, fraction);
        }
        tf.translation = Val2::px(pose.offset.x, pose.offset.y);
        tf.scale = Vec2::splat(pose.scale);
        tf.rotation = Rot2::radians(pose.angle);
        next.push((card.pile, card.index, pose));
    }
    *last = next;
}

#[test]
fn any_selected_slot_remains_visible_in_order() {
    for (width, capacity) in [(550., 1), (800., 3), (1200., 5)] {
        for count in 1..=42 {
            for selected in 0..count {
                let range = window_range(width, count, selected);
                assert!(range.contains(&selected));
                assert_eq!(range.len(), capacity.min(count));
                assert!(range.end <= count);
            }
        }
    }
}
