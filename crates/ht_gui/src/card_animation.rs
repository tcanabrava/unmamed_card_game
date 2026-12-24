//! Host-specific departing-card selection and content.
use crate::prelude::*;
pub(crate) use ht_cards_view::animation::*;
/// Keep a played card visible long enough to leave the hand instead of popping away.
pub(crate) fn departing_cards(
    commands: &mut Commands,
    fonts: &Fonts,
    state: &UiState,
    poses: &CardPoses,
    size: Vec2,
    played: Option<(&str, &ht_battle::Modifiers)>,
) {
    let keys: std::collections::BTreeSet<_> = state
        .game
        .hand
        .iter()
        .enumerate()
        .map(|(i, id)| {
            format!(
                "{}:{}:{}",
                state.game.seed,
                id,
                state.game.hand[..i]
                    .iter()
                    .filter(|other| *other == id)
                    .count()
            )
        })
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
        commands
            .spawn((
                CardExit {
                    elapsed: 0.,
                    destination: battle.map(|_| {
                        Vec2::new(size.x * 0.25 - width / 2., size.y * 0.52 - height / 2.)
                    }),
                    left: pose.left,
                    top: pose.top,
                    transform: pose.transform,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(pose.left),
                    top: Val::Px(pose.top),
                    width: Val::Px(if battle.is_some() { width } else { CARD_W }),
                    height: Val::Px(if battle.is_some() { height } else { CARD_H }),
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
                if let Some(enc) = battle {
                    let card = &state.data.cards[id];
                    let mods = played
                        .filter(|(played_id, _)| *played_id == id)
                        .map_or(&enc.player_state, |(_, before)| before);
                    combat_face(c, fonts, card, card.battle, Some((mods, width)), |_| {});
                } else {
                    card_face(c, fonts, state, id)
                }
            });
    }
}
