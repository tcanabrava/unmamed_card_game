//! A small turn compass: current place, current stage, and the next legal action.
use crate::prelude::*;
#[derive(Debug, PartialEq)]
pub(crate) struct TurnCue {
    pub stage: Option<usize>,
    pub title: UiText,
    pub instruction: UiText,
}
pub(crate) fn turn_cue(phase: &Phase) -> TurnCue {
    let (stage, title, instruction) = match phase {
        Phase::Bus => (
            Some(0),
            msg("ui-before-you-go"),
            msg("ui-help-and-movement-cards-can-be-played-before-the-roll"),
        ),
        Phase::Move { .. } => (
            Some(1),
            msg("ui-choose-a-stop"),
            msg("ui-inspect-a-building-first-travel-here-confirms-the-move"),
        ),
        Phase::Node => (
            Some(2),
            msg("ui-at-this-stop"),
            msg("ui-choose-an-action-here-or-end-your-turn"),
        ),
        Phase::Encounter(_) => (
            Some(2),
            msg("ui-choose-your-answer"),
            msg("ui-read-their-intent-pick-a-card-then-click-it-again-to-respond"),
        ),
        Phase::Draft { .. } => (None, msg("ui-chapter-reward"), msg("ui-choose-one-new-card-to-keep")),
        Phase::FinalExam(_) => (
            None,
            msg("ui-the-defence"),
            msg("ui-choose-what-really-happened-correct-memories-earn-a-roll"),
        ),
        Phase::GameOver { .. } => (
            None,
            msg("ui-run-ended"),
            msg("ui-open-new-game-when-you-are-ready-for-another-run"),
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
                msg("turn-place").arg("place",place_name(game,&game.position)),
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
                        for (i, label) in [msg("ui-1-roll"), msg("ui-2-travel"), msg("ui-3-act")]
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
            panel.spawn(text(fonts, cue.instruction, 13., TEXT));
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
        assert!(!turn_cue(&Phase::Bus).instruction.english().is_empty());
    }
}
