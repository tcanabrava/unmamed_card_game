//! A small turn compass: current place, current stage, and the next legal action.
use crate::prelude::*;
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TurnCue {
    pub stage: Option<usize>,
    pub title: &'static str,
    pub instruction: &'static str,
}
pub(crate) fn turn_cue(phase: &Phase) -> TurnCue {
    let (stage, title, instruction) = match phase {
        Phase::Bus => (
            Some(0),
            "Before you go",
            "Help and movement cards can be played before the roll.",
        ),
        Phase::Move { .. } => (
            Some(1),
            "Choose a stop",
            "Inspect a building first. Travel here confirms the move.",
        ),
        Phase::Node => (
            Some(2),
            "At this stop",
            "Choose an action here, or end your turn.",
        ),
        Phase::Encounter(_) => (
            Some(2),
            "Choose your answer",
            "Read their intent. Pick a card, then click it again to respond.",
        ),
        Phase::Draft { .. } => (None, "Chapter reward", "Choose one new card to keep."),
        Phase::FinalExam(_) => (
            None,
            "The defence",
            "Choose what really happened. Correct memories earn a roll.",
        ),
        Phase::GameOver { .. } => (
            None,
            "Run ended",
            "Open New game when you are ready for another run.",
        ),
    };
    TurnCue {
        stage,
        title,
        instruction,
    }
}
pub(crate) fn turn_compass(parent: &mut ChildSpawnerCommands, fonts: &Fonts, game: &Game) {
    let cue = turn_cue(&game.phase);
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.),
                padding: UiRect::vertical(Val::Px(5.)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel.spawn(bold(
                fonts,
                format!("At {}", game.node_name(&game.position)),
                14.,
                PLAYER_COLOR,
            ));
            if let Some(active) = cue.stage {
                panel
                    .spawn(Node {
                        column_gap: Val::Px(6.),
                        ..default()
                    })
                    .with_children(|row| {
                        for (i, label) in ["1 · Roll", "2 · Travel", "3 · Act"]
                            .into_iter()
                            .enumerate()
                        {
                            row.spawn((
                                Node {
                                    padding: UiRect::axes(Val::Px(8.), Val::Px(4.)),
                                    border_radius: BorderRadius::all(Val::Px(5.)),
                                    ..default()
                                },
                                BackgroundColor(if i == active {
                                    Color::srgb(0.24, 0.19, 0.07)
                                } else {
                                    Color::srgb(0.09, 0.10, 0.13)
                                }),
                                Pickable::IGNORE,
                            ))
                            .with_child(bold(
                                fonts,
                                label,
                                12.,
                                if i == active { GOLD } else { DIM },
                            ));
                        }
                    });
            } else {
                panel.spawn(bold(fonts, cue.title, 15., GOLD));
            }
        });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_turn_compass_follows_legal_roll_travel_and_action_phases() {
        assert_eq!(turn_cue(&Phase::Bus).stage, Some(0));
        assert_eq!(turn_cue(&Phase::Move { steps: 4 }).stage, Some(1));
        assert_eq!(turn_cue(&Phase::Node).stage, Some(2));
        let draft = turn_cue(&Phase::Draft { choices: vec![] });
        assert_eq!(draft.stage, None);
        assert!(draft.instruction.contains("Choose"));
        assert!(!turn_cue(&Phase::Bus).instruction.is_empty());
    }
}
