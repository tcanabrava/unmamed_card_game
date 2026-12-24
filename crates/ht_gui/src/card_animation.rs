//! Host-specific departing-card selection and content.
use crate::prelude::*;
pub(crate) use ht_cards_view::animation::*;
pub(crate) fn fan_key(game: &Game, index: usize) -> String {
    let id = &game.hand[index];
    let copy = game.hand[..index]
        .iter()
        .filter(|other| *other == id)
        .count();
    format!("{}:{id}:{copy}", game.seed)
}

/// Keep a played card visible long enough to leave the hand instead of popping away.
pub(crate) fn departing_cards(
    commands: &mut Commands,
    fonts: &Fonts,
    state: &UiState,
    poses: &CardPoses,
    size: Vec2,
    played: Option<(&str, &ht_battle::Modifiers)>,
) {
    let keys: BTreeSet<_> = (0..state.game.hand.len())
        .map(|i| fan_key(&state.game, i))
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
        let battle = match &state.game.phase {
            Phase::Encounter(e) => Some(e),
            _ => None,
        };
        let width = combat_fan(size).card_width;
        let height = combat_height(size);
        let view = if let Some(enc) = battle {
            let mods = played
                .filter(|(played_id, _)| *played_id == id)
                .map_or(&enc.player_state, |(_, before)| before);
            CardView::Battle(mods, width)
        } else {
            CardView::Map { ready: true, width }
        };
        let entity = spawn_exit(commands, fonts, &state.data.cards[id], pose, size, view);
        commands.entity(entity).insert(CardExit {
            elapsed: 0.,
            destination: battle
                .map(|_| Vec2::new(size.x * 0.25 - width / 2., size.y * 0.52 - height / 2.)),
            left: pose.left,
            top: pose.top,
            transform: pose.transform,
        });
    }
}

pub(crate) fn spawn_exit(
    commands: &mut Commands,
    fonts: &Fonts,
    card: &ht_core::data::Card,
    pose: &CardPose,
    size: Vec2,
    view: CardView,
) -> Entity {
    let width = combat_fan(size).card_width;
    let height = combat_height(size);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(pose.left),
                top: Val::Px(pose.top),
                width: Val::Px(width),
                height: Val::Px(height),
                flex_direction: FlexDirection::Column,
                border_radius: BorderRadius::all(Val::Px(14.)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(CARD_FACE),
            pose.transform,
            GlobalZIndex(60),
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            render_card(c, fonts, card, card.battle, view, |_| {});
        })
        .id()
}
