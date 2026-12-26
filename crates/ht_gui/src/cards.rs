//! Playing cards: the card face, free-standing cards and the hand fan.

use ht_core::data::Rarity;
use crate::prelude::*;

/// Only effects that the overworld actually applies. Resolve belongs to a fight.
fn map_effects(card: &ht_core::data::Card) -> Vec<Effect> {
    match card.kind {
        CardKind::Help => card
            .good
            .iter()
            .flat_map(|outcome| &outcome.effects)
            .filter(|effect| !matches!(effect, Effect::Resolve { .. }))
            .cloned()
            .collect(),
        CardKind::Modifier if card.bus_bonus != 0 => vec![Effect::Bus {
            amount: card.bus_bonus,
        }],
        _ => vec![],
    }
}

fn map_badge(effect: &Effect) -> UiText {
    match effect {
        Effect::Peek { amount } => msg("card-map-peek").arg("count", *amount),
        Effect::Bus { amount } => msg("card-map-move").arg("amount", signed(*amount)),
        _ => effects_text(std::slice::from_ref(effect)),
    }
}

pub(crate) enum CardView<'a> {
    Battle(&'a ht_battle::Modifiers, f32),
    Map { ready: bool, width: f32 },
    Details,
    Upgrade(ht_battle::Card),
}

/// Pile browser and chapter rewards use the same picture and role as the hand.
pub(crate) fn card_face(c: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, id: &str) {
    let card = &state.data.cards[id];
    render_card(c, fonts, card, card.battle, CardView::Details, |body| {
        let effects = map_effects(card);
        if !effects.is_empty() {
            body.spawn(text(
                fonts,
                msg("battle-world-utility").arg("effects", effects_text(&effects)),
                12.,
                INK,
            ));
        }
        body.spawn(text(
            fonts,
            content("card", id, "text", &card.text),
            12.,
            INK,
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

/// Keep the lower badge out of sight when the hand is tucked below the map.
#[derive(Component)]
pub(crate) struct MapBadge(Entity);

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

pub(crate) fn render_card(
    c: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    card: &ht_core::data::Card,
    battle: ht_battle::Card,
    view: CardView<'_>,
    extra: impl Fn(&mut ChildSpawnerCommands),
) {
    use ht_battle::CardKind::*;
    let ink = match battle.kind {
        CashIn => Color::srgb(0.66, 0.12, 0.32),
        DoubleStrike => Color::srgb(0.76, 0.24, 0.1),
        Attack => Color::srgb(0.73, 0.12, 0.13),
        Expose => Color::srgb(0.55, 0.14, 0.62),
        Defense => Color::srgb(0.05, 0.33, 0.63),
        PowerTrip => Color::srgb(0.06, 0.42, 0.29),
        WebSearch => Color::srgb(0.68, 0.31, 0.03),
    };
    let base = ht_battle::Modifiers::default();
    let (mods, width) = match view {
        CardView::Battle(mods, width) => (mods, width),
        CardView::Map { width, .. } => (&base, width),
        CardView::Details | CardView::Upgrade(_) => (&base, CARD_W),
    };
    let details = matches!(view, CardView::Details | CardView::Upgrade(_));
    let muted = matches!(view, CardView::Map { ready: false, .. });
    let effects = if matches!(view, CardView::Map { .. }) {
        map_effects(card)
    } else {
        vec![]
    };
    let utility = effects.first();
    let role = if let Some(effect) = utility {
        match effect {
            Effect::Bus { .. } => msg("card-map-travel"),
            _ => msg("card-map-help"),
        }
    } else {
        match ht_core::message::battle_twist(battle.twist) {
            Some((tag, _)) => msg("battle-twisted-role")
                .arg("role", crate::battle_view::move_label(battle.kind))
                .arg("twist", tag),
            None => crate::battle_view::move_label(battle.kind),
        }
    };
    let ink = if utility.is_some() { MAP_INK } else { ink };
    let is_battle = matches!(view, CardView::Battle(..));
    let live_attack = is_battle && battle.kind.is_attack();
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
            color: if muted {
                Color::srgb(0.78, 0.79, 0.85)
            } else {
                Color::WHITE
            },
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        Node {
            width: Val::Percent(100.),
            height: Val::Percent(if details { 34. } else { 48. }),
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
        .with_child(bold(fonts, role, 12. * scale, Color::WHITE));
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
            if matches!(view, CardView::Map { .. }) {
                badge.insert(MapBadge(root));
            }
            if primed {
                badge.insert(crate::battle_art::Primed);
            }
            badge.with_children(|label| {
                let mut amount = label.spawn(bold(
                    fonts,
                    if let CardView::Upgrade(after) = view {
                        format!("{} → {}", live.amount(), Strength::new(after, &base).amount()).into()
                    } else {
                        utility.map_or_else(|| UiText::from(live.amount()), map_badge)
                    },
                    if utility.is_some() {
                        14. * scale
                    } else {
                        18. * scale
                    },
                    if primed { INK } else { Color::WHITE },
                ));
                if live_attack {
                    amount.insert(readout(Part::Badge(ink)));
                }
            });
        });
        if is_battle {
            extra(art);
        }
    });
    c.spawn((
        Node {
            width: percent(100.),
            flex_grow: 1.,
            min_height: px(0.),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceEvenly,
            padding: UiRect {
                right: if details { px(10.) } else { percent(19.) },
                ..UiRect::axes(px(8. * scale), px(2.))
            },
            ..default()
        },
        BackgroundColor(paper(card.rarity)),
        Pickable::IGNORE,
    ))
    .with_children(|face| {
        face.spawn(bold(
            fonts,
            content("card", &card.id, "name", &card.name),
            15.5 * scale,
            INK,
        ));
        if details {
            face.spawn(bold(
                fonts,
                msg("battle-card-cost").arg("rarity", msg(card.rarity.label())),
                11.,
                ink,
            ));
            face.spawn((
                ScrollablePanel,
                ScrollPosition::default(),
                Node {
                    flex_grow: 1.,
                    min_height: px(0.),
                    width: percent(100.),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
            ))
            .with_children(|scroll| {
                scroll
                    .spawn((
                        Node {
                            width: percent(100.),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(6.),
                            flex_shrink: 0.,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|body| {
                        body.spawn(bold(
                            fonts,
                            battle_card_text(battle_preview(match view {
                                CardView::Upgrade(after) => after,
                                _ => battle,
                            })),
                            14.,
                            ink,
                        ));
                        if let Some((_, rule)) = ht_core::message::battle_twist(battle.twist) {
                            body.spawn(bold(fonts, rule, 13., ink));
                        }
                        extra(body);
                    });
            });
        } else {
            let effect = match effects.as_slice() {
                [] => live.effect(battle.kind),
                [_] => msg("card-map-before-roll"),
                [_, rest @ ..] => text_list(rest.iter().map(map_badge)),
            };
            let mut label = face.spawn(bold(fonts, effect, 12.5 * scale, ink));
            if live_attack {
                label.insert(readout(Part::Effect));
            }
        }
    });
    if let Some((mark, height)) = crate::battle_art::Official::new(card.rarity) {
        // Below the role, and clear of the edge the next card in a fan covers.
        let size = if details { 46. } else { 31. * scale };
        c.spawn((
            mark,
            ImageNode::default(),
            Node {
                position_type: PositionType::Absolute,
                top: px(if details { 26. } else { 21. * scale }),
                right: if details { px(12.) } else { percent(27.) },
                width: px(size),
                height: px(size * height),
                ..default()
            },
            UiTransform::from_rotation(Rot2::degrees(6.)),
            Pickable::IGNORE,
        ));
    }
    if is_battle {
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
    }
}

/// Copy paper is greyish; a notary insists on parchment.
fn paper(rarity: Rarity) -> Color {
    match rarity {
        Rarity::Common => Color::srgb(0.9, 0.91, 0.91),
        Rarity::Uncommon => CARD_FACE,
        Rarity::Rare => Color::srgb(0.98, 0.91, 0.74),
    }
}

const MAP_INK: Color = Color::srgb(0.025, 0.35, 0.34);
const READY: Color = Color::srgb(0.39, 1., 0.79);

fn battle_preview(mut battle: ht_battle::Card) -> ht_battle::Card {
    if battle.kind == ht_battle::CardKind::DoubleStrike {
        battle.power *= 2;
    }
    battle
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
            Phase::GameOver { .. } | Phase::Draft { .. } | Phase::Store | Phase::FinalExam(_)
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
    let layout = hand_layout(size, &g.phase);
    for (i, id) in g.hand.iter().enumerate() {
        let card = &state.data.cards[id];
        let (left, top, angle) = layout.position(i, n);

        let picked = picked_slot == Some(i);
        let selected = state.selected.contains(&i);
        let playable = card_unavailable(&g.phase, card).is_none();

        let focus = |raised| {
            if battle.is_some() {
                combat_focus(raised)
            } else {
                map_focus(size, top, raised)
            }
        };
        let rest = if picked || selected {
            focus(true)
        } else {
            UiTransform::from_rotation(Rot2::radians(angle))
        };
        let hover = if picked || selected {
            rest
        } else {
            focus(false)
        };
        let z = if picked { 2000 } else { i as i32 };
        let border = if picked || selected {
            GOLD
        } else if battle.is_none() && playable {
            READY
        } else {
            Color::srgb(0.25, 0.25, 0.25)
        };
        let face = if playable || picked {
            CARD_FACE
        } else {
            Color::srgb(0.80, 0.78, 0.73)
        };

        let key = fan_key(g, i);
        let pose = motion.0.get(&key).copied().unwrap_or(CardPose {
            left,
            top: size.y + 40.,
            transform: UiTransform::from_rotation(Rot2::radians(angle)),
        });
        let mut item = root.spawn((
            CardTween { key, left, top },
            combat_node(
                &layout,
                pose.left,
                pose.top,
                if picked || selected { 4. } else { 2. },
            ),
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
        } else if playable {
            item.insert(BoxShadow::new(
                READY.with_alpha(0.45),
                px(0.),
                px(0.),
                px(2.),
                px(10.),
            ));
        }
        item.with_children(|c| {
            if let Some(enc) = battle {
                render_card(
                    c,
                    fonts,
                    card,
                    card.battle,
                    CardView::Battle(&enc.player_state, layout.card_width),
                    |row| crate::battle_combo::badge(row, fonts, i, layout.card_width),
                );
                if i < enc.locked_slots() {
                    held_overlay(c, fonts);
                }
            } else {
                render_card(
                    c,
                    fonts,
                    card,
                    card.battle,
                    CardView::Map {
                        ready: playable,
                        width: layout.card_width,
                    },
                    |_| {},
                );
            }
        });
    }

    if battle.is_none()
        && let Some(i) = picked_slot
        && let Some(id) = g.hand.get(i)
    {
        let card = &state.data.cards[id];
        let width = 374_f32.min((size.x - 24.).max(1.));
        let center = layout.position(i, n).0 + layout.card_width / 2.;
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px((center - width / 2.).clamp(0., (size.x - width).max(0.))),
                width: px(width),
                bottom: px(combat_height(size) * 1.10 + 26.),
                padding: UiRect::axes(px(13.), px(10.)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5.),
                border: UiRect::all(px(3.)),
                border_radius: BorderRadius::all(px(8.)),
                ..default()
            },
            framed(),
            GlobalZIndex(19),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel.spawn(bold(fonts, card_hint(state, card), 14., TAB));
            let effects = map_effects(card);
            if !effects.is_empty() {
                panel.spawn(bold(
                    fonts,
                    msg("card-map-preview").arg("effects", effects_text(&effects)),
                    13.,
                    GOOD_INK,
                ));
            }
            panel.spawn(bold(
                fonts,
                battle_card_text(battle_preview(card.battle)),
                13.,
                INK,
            ));
            if let Some((_, rule)) = ht_core::message::battle_twist(card.battle.twist) {
                panel.spawn(text(fonts, rule, 13., INK));
            }
            panel.spawn(text(
                fonts,
                content("card", id, "text", &card.text),
                13.,
                PENCIL,
            ));
        });
    }
}

/// Keep each slot on the same arc across phases. Only the vertical offset changes.
pub(crate) fn hand_layout(size: Vec2, phase: &Phase) -> ht_cards_view::FanLayout {
    let mut layout = combat_fan(size);
    let h = combat_height(size);
    layout.peek = match phase {
        // Leave the corners just offscreen before rolling. During travel only
        // the artwork and top role tabs should break the bottom edge.
        Phase::Bus => layout.peek - 14.,
        Phase::Move { .. } | Phase::Node => 0.46 * h,
        _ => layout.peek,
    };
    layout
}

fn map_focus(size: Vec2, top: f32, picked: bool) -> UiTransform {
    let mut focus = combat_focus(picked);
    // Hover keeps the lower edge under the pointer. Selection pins it above the edge.
    let bottom = top + combat_height(size) * (1. + focus.scale.y) / 2.;
    let lift = size.y - bottom - if picked { 16. } else { 0. };
    // A card already visible before rolling should never move down on hover.
    focus.translation.y = px(lift.min(if picked { -18. } else { -5. }));
    focus
}

/// Open the overlap to the right of a raised card, where the next title
/// starts. Taper the shift near the two piles and keep the original arc.
fn fan_shift(index: usize, count: usize, focus: Option<usize>) -> f32 {
    let Some(i) = focus.filter(|i| i + 1 < count) else {
        return 0.;
    };
    let from_edge = if index <= i { index } else { count - 1 - index };
    let gap = 0.06 + 0.04 * from_edge.min(2) as f32;
    if index <= i { -gap } else { gap }
}

pub(crate) fn spread_card(
    fan: &mut FanCard,
    node: &Node,
    index: usize,
    count: usize,
    focus: Option<usize>,
    picked: bool,
) {
    let Val::Px(width) = node.width else {
        return;
    };
    let shift = px(width * fan_shift(index, count, focus));
    if fan.rest.translation.x != shift {
        fan.rest.translation.x = shift;
        // A hovered card stays under the pointer until selection.
        if picked {
            fan.hover.translation.x = shift;
        }
    }
}

pub(crate) fn spread_map_hand(
    state: Res<UiState>,
    mut cards: Query<(&mut FanCard, &Node, &UiAction), Without<crate::battle_combo::Slot>>,
    mut badges: Query<(&MapBadge, &mut Visibility)>,
) {
    let tucked = matches!(state.game.phase, Phase::Move { .. } | Phase::Node);
    for (badge, mut visibility) in &mut badges {
        let hidden = tucked
            && cards.get(badge.0).is_ok_and(|(fan, _, action)| {
                !fan.hovered && matches!(action, UiAction::Hand(i) if state.picked != Some(*i))
            });
        visibility.set_if_neq(if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    let focus = state.picked.or_else(|| {
        cards.iter().find_map(|(fan, _, action)| match action {
            UiAction::Hand(i) if fan.hovered => Some(*i),
            _ => None,
        })
    });
    for (mut fan, node, action) in &mut cards {
        if let UiAction::Hand(i) = action {
            spread_card(
                &mut fan,
                node,
                *i,
                state.game.hand.len(),
                focus,
                state.picked == Some(*i),
            );
        }
    }
}

pub(crate) fn combat_height(size: Vec2) -> f32 {
    (size.y * 0.205).clamp(154., 214.)
}

/// The common hand geometry, with room for the entire tilted card in combat.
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
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        flex_direction: FlexDirection::Column,
        border: UiRect::all(px(border)),
        border_radius: BorderRadius::all(px(10.)),
        overflow: Overflow::clip(),
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exploration_keeps_the_arc_and_raises_every_card_fully_into_view() {
        for size in [
            Vec2::new(960., 700.),
            Vec2::new(1280., 720.),
            Vec2::new(1600., 960.),
            Vec2::new(1920., 1080.),
        ] {
            let combat = combat_fan(size);
            let bus = hand_layout(size, &Phase::Bus);
            let travel = hand_layout(size, &Phase::Move { steps: 2 });
            assert_eq!(travel.peek, hand_layout(size, &Phase::Node).peek);
            assert!(travel.peek <= CARD_PEEK && travel.peek < bus.peek && bus.peek < combat.peek);
            for fan in [&bus, &travel] {
                assert_eq!(fan.card_width, combat.card_width);
                for n in 1..=10 {
                    for i in 0..n {
                        let (x, y, angle) = fan.position(i, n);
                        let (bx, _, ba) = combat.position(i, n);
                        assert_eq!((x, angle), (bx, ba));
                        for picked in [false, true] {
                            let focus = map_focus(size, y, picked);
                            let Val::Px(lift) = focus.translation.y else {
                                panic!()
                            };
                            let h = combat_height(size);
                            let base = y + lift + h * (1. + focus.scale.y) / 2.;
                            let expected = size.y - if picked { 16. } else { 0. };
                            assert!(base <= expected + 0.01);
                            assert!(lift < 0.);
                            if fan.peek == travel.peek {
                                assert!((base - expected).abs() < 0.01);
                                // The rotated midpoint of the left edge of the
                                // title area must remain below the viewport.
                                let title_edge = y + h / 2.
                                    - 0.02 * h * angle.cos()
                                    - fan.card_width / 2. * angle.sin().abs();
                                assert!(title_edge >= size.y - 0.01);
                            }
                            assert_eq!(focus.rotation, Rot2::IDENTITY);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn map_badges_show_only_effects_that_apply_before_the_roll() {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        for card in data.cards.values() {
            let effects = map_effects(card);
            assert_eq!(
                !effects.is_empty(),
                card_unavailable(&Phase::Bus, card).is_none(),
                "{}",
                card.id
            );
            assert!(!effects.iter().any(|e| matches!(e, Effect::Resolve { .. })));
        }
        let cafe = map_effects(&data.cards["portuguese_cafe"]);
        assert_eq!(map_badge(&cafe[0]).english(), "+2 social");
        let bike = map_effects(&data.cards["secondhand_bike"]);
        assert_eq!(map_badge(&bike[0]).english(), "+3 move");
        assert_eq!(effects_text(&bike).english(), "+3 movement, €−20");
        let peek = map_effects(&data.cards["been_there_before"]);
        assert_eq!(map_badge(&peek[0]).english(), "Peek 3");
    }

    #[test]
    fn one_hand_uses_the_same_illustrations_and_slots_with_contextual_badges() {
        use crate::battle_art::Illustration;
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::practice_battle(data, 122, "politician").unwrap();
        game.hand = ["portuguese_cafe", "polite_excuse", "portuguese_cafe"]
            .map(String::from)
            .to_vec();
        let battle = game.phase.clone();
        let fonts = Fonts {
            regular: default(),
            bold: default(),
        };
        let mut keys = Vec::new();
        for phase in [Phase::Bus, Phase::Node, battle] {
            game.phase = phase;
            let state = crate::playtest::state_for(game.clone());
            let mut app = App::new();
            app.world_mut()
                .commands()
                .spawn(Node::default())
                .with_children(|row| {
                    hand_fan(
                        row,
                        &fonts,
                        &state,
                        Vec2::new(1280., 720.),
                        &CardPoses::default(),
                        None,
                    );
                });
            app.world_mut().flush();
            let world = app.world_mut();
            assert_eq!(world.query::<&Illustration>().iter(world).count(), 3);
            let slots = world
                .query::<&CardTween>()
                .iter(world)
                .map(|t| t.key.clone())
                .collect::<BTreeSet<_>>();
            assert_eq!(slots.len(), 3);
            keys.push(slots);
            let labels = world
                .query::<&Text>()
                .iter(world)
                .map(|t| t.0.as_str())
                .collect::<Vec<_>>();
            assert_eq!(
                labels.contains(&"+2 social"),
                !matches!(game.phase, Phase::Encounter(_))
            );
            assert_eq!(
                world
                    .query::<&crate::battle_combo::Slot>()
                    .iter(world)
                    .count(),
                if matches!(game.phase, Phase::Encounter(_)) {
                    3
                } else {
                    0
                }
            );
            if !matches!(game.phase, Phase::Encounter(_)) {
                let ready = world
                    .query_filtered::<&BorderColor, With<CardTween>>()
                    .iter(world)
                    .filter(|b| b.top == READY)
                    .count();
                let rolling = matches!(game.phase, Phase::Bus);
                assert_eq!(ready, if rolling { 2 } else { 0 });
                app.insert_resource(state)
                    .add_systems(Update, spread_map_hand);
                for hover in [false, true] {
                    let world = app.world_mut();
                    for (mut fan, action) in
                        world.query::<(&mut FanCard, &UiAction)>().iter_mut(world)
                    {
                        fan.hovered = hover && matches!(action, UiAction::Hand(1));
                    }
                    app.update();
                    let world = app.world_mut();
                    let visible = world
                        .query_filtered::<&Visibility, With<MapBadge>>()
                        .iter(world)
                        .filter(|v| **v != Visibility::Hidden)
                        .count();
                    assert_eq!(visible, if rolling { 3 } else { usize::from(hover) });
                }
            }
        }
        assert_eq!(keys[0], keys[1]);
        assert_eq!(keys[1], keys[2]);
    }

    #[test]
    fn spread_only_around_a_card_with_a_right_neighbor() {
        for i in 0..5 {
            assert_eq!(fan_shift(i, 5, None), 0.);
            assert_eq!(fan_shift(i, 5, Some(4)), 0.);
        }
        for focus in 0..4 {
            let shift = |i| fan_shift(i, 5, Some(focus));
            assert!(shift(focus + 1) - shift(focus) > 0.19);
            assert!(shift(0).abs() <= 0.06 && shift(4).abs() <= 0.06);
        }
    }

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
