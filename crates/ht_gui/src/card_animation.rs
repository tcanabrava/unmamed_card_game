//! Host-specific departing-card selection and content.
use crate::prelude::*;
pub(crate) use ht_cards_view::animation::*;
/// Keep a played card visible long enough to leave the hand instead of popping away.
pub(crate) fn departing_cards(
    commands: &mut Commands,
    fonts: &Fonts,
    state: &UiState,
    poses: &CardPoses,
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
        commands
            .spawn((
                CardExit {
                    elapsed: 0.,
                    left: pose.left,
                    top: pose.top,
                    transform: pose.transform,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(pose.left),
                    top: Val::Px(pose.top),
                    width: Val::Px(CARD_W),
                    height: Val::Px(CARD_H),
                    border_radius: BorderRadius::all(Val::Px(14.)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(CARD_FACE),
                pose.transform,
                GlobalZIndex(60),
                Pickable::IGNORE,
            ))
            .with_children(|c| card_face(c, fonts, state, id));
    }
}
