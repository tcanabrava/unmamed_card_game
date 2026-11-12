//! Small data-authored arrival dialogue, persisted with the campaign run.
use crate::prelude::*;
use serde::Deserialize;
use std::sync::OnceLock;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    speaker: String,
    title: String,
    body: String,
    action: String,
    #[serde(default)]
    note: Option<String>,
}
fn lines() -> &'static [Line] {
    static LINES: OnceLock<Vec<Line>> = OnceLock::new();
    LINES.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/dialogue/arrival.json"))
            .expect("validated arrival dialogue")
    })
}
pub(crate) fn story_active(game: &Game) -> bool {
    game.nationality.is_some() && game.story_page < 3
}
#[derive(Component)]
pub(crate) struct StoryRoot;
pub(crate) fn render_story(
    mut commands: Commands,
    state: Res<UiState>,
    fonts: Option<Res<Fonts>>,
    mut previous: Local<Option<(u64, Option<ht_core::game::Nationality>, u8, u32, i32)>>,
    roots: Query<Entity, With<StoryRoot>>,
) {
    let Some(fonts) = fonts else { return };
    let key = (
        state.game.seed,
        state.game.nationality,
        state.game.story_page,
        state.game.round,
        state.game.student.money,
    );
    if *previous == Some(key) {
        return;
    }
    *previous = Some(key);
    for e in &roots {
        commands.entity(e).despawn();
    }
    if !story_active(&state.game) {
        return;
    }
    let profile = state.game.nationality.unwrap().profile();
    let line = &lines()[state.game.story_page as usize];
    let body = line
        .body
        .replace("{country}", &profile.country)
        .replace("{barriers}", &profile.description)
        .replace("{money}", &state.game.student.money.to_string());
    commands
        .spawn((
            StoryRoot,
            MapUiBlocker,
            GlobalZIndex(800),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.025, 0.035, 0.88)),
        ))
        .with_children(|root| {
            root.spawn((
                ScrollablePanel,
                ScrollPosition::default(),
                Node {
                    width: Val::Px(650.),
                    max_width: Val::Percent(92.),
                    max_height: Val::Percent(90.),
                    padding: UiRect::all(Val::Px(30.)),
                    overflow: Overflow::scroll_y(),
                    border_radius: BorderRadius::all(Val::Px(14.)),
                    ..default()
                },
                BackgroundColor(PANEL),
            ))
            .with_children(|outer| {
                outer
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(20.),
                        flex_shrink: 0.,
                        width: Val::Percent(100.),
                        ..default()
                    })
                    .with_children(|panel| {
                        panel.spawn(bold(
                            &fonts,
                            format!("{} · {} / 3", line.speaker, state.game.story_page + 1),
                            14.,
                            Color::srgb(0.1, 0.9, 0.92),
                        ));
                        panel.spawn(bold(&fonts, line.title.clone(), 28., TEXT));
                        panel.spawn(text(&fonts, body, 18., TEXT));
                        if let Some(note) = &line.note {
                            panel.spawn(text(&fonts, note, 12., DIM));
                        }
                        button(
                            panel,
                            &fonts,
                            &format!("{} [Enter]", line.action),
                            Some(UiAction::StoryNext),
                        );
                        if state.game.story_page > 0 {
                            button(panel, &fonts, "Back", Some(UiAction::StoryBack));
                        }
                        panel.spawn(text(&fonts, "No hurry. The clock waits here.", 12., DIM));
                    });
            });
        });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arrival_blocks_gameplay_and_dialogue_does_not_advance_time() {
        let data = Arc::new(
            GameData::load(std::path::Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/data"
            )))
            .unwrap(),
        );
        let game =
            Game::new_campaign(data.clone(), 1867, ht_core::game::Nationality::Avelune).unwrap();
        let mut state = UiState {
            game,
            data,
            inspected: None,
            finder: default(),
            dirty: true,
            map_dirty: true,
            log: default(),
            selected: vec![],
            picked: None,
            last_size: Vec2::ZERO,
            recenter: false,
            turn_marker: (0, 0),
        };
        state.dispatch(UiAction::RollBus);
        assert!(matches!(state.game.phase, Phase::Bus));
        assert!(state.game.dice_roll.is_none());
        for page in 1..=3 {
            state.dispatch(UiAction::StoryNext);
            assert_eq!(state.game.story_page, page);
            assert_eq!(state.game.round, 1);
        }
        state.dispatch(UiAction::RollBus);
        assert!(matches!(state.game.phase, Phase::Move { .. }));
        assert_eq!(state.game.dice_roll.as_ref().unwrap().sides, 6);
    }
    #[test]
    fn opening_has_three_authored_pages_with_a_concrete_first_action() {
        assert_eq!(lines().len(), 3);
        assert!(lines()[1].note.as_ref().unwrap().contains("fictional"));
        assert!(lines()[2].body.contains("Travel here"));
        assert!(
            lines()
                .iter()
                .all(|l| !l.action.is_empty() && !l.body.is_empty())
        );
    }
}
