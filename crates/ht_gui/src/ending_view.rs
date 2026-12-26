//! The last page of a run: how it ended, in what state, and the way to the next.
use crate::prelude::*;
use ht_core::data::EndingCause;

/// The defence ends in the room where it was held.
pub(crate) fn before_the_jury(phase: &Phase) -> bool {
    matches!(
        phase,
        Phase::GameOver {
            cause: EndingCause::Graduated | EndingCause::FailedExam,
            ..
        }
    )
}

#[derive(Component)]
pub(crate) struct EndingRoot;

pub(crate) fn render(
    mut commands: Commands,
    state: Res<UiState>,
    fonts: Option<Res<Fonts>>,
    assets: Res<AssetServer>,
    roots: Query<Entity, With<EndingRoot>>,
    mut previous: Local<Option<(u64, String)>>,
) {
    let Some(fonts) = fonts else { return };
    let g = &state.game;
    let page = match &g.phase {
        Phase::GameOver { cause, text } => Some((*cause, text)),
        _ => None,
    };
    let key = page.map(|(cause, text)| (g.seed, format!("{cause:?}{text}")));
    if *previous == key {
        return;
    }
    *previous = key;
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    let Some((cause, ending)) = page else { return };
    let won = cause == EndingCause::Graduated;
    let ending = state
        .data
        .endings
        .iter()
        .find(|e| e.text == *ending)
        .map_or_else(
            || UiText::from(ending.clone()),
            |e| content("ending", &e.id, "text", ending),
        );
    let centered = || TextLayout::justify(Justify::Center);
    commands
        .spawn((
            EndingRoot,
            MapUiBlocker,
            // Over the piles and the hand, which are of no use any more.
            GlobalZIndex(20),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.08, 0.62)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(600),
                    max_width: percent(92),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(3)),
                    border_radius: BorderRadius::all(px(12)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                framed(),
            ))
            .with_children(|paper| {
                paper
                    .spawn((
                        Node {
                            width: percent(100),
                            justify_content: JustifyContent::Center,
                            padding: UiRect::axes(px(20), px(12)),
                            ..default()
                        },
                        BackgroundColor(if won { GOLD } else { BAD_INK }),
                    ))
                    .with_child((
                        bold(
                            &fonts,
                            msg(format!("ending-{}", format!("{cause:?}").to_lowercase())),
                            38.,
                            if won { INK } else { Color::WHITE },
                        ),
                        centered(),
                    ));
                paper
                    .spawn(Node {
                        width: percent(100),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(12),
                        padding: UiRect::new(px(28), px(28), px(18), px(16)),
                        ..default()
                    })
                    .with_children(|body| {
                        let line = msg(if won { "ending-won" } else { "ending-lost" });
                        body.spawn((
                            text(&fonts, line.arg("rounds", g.round), 16., PENCIL),
                            centered(),
                        ));
                        body.spawn((bold(&fonts, ending, 21., INK), centered()));
                        summary(body, &fonts, &assets, g);
                        primary_button(body, &fonts, msg("ui-new-game-n"), UiAction::NewGame);
                        body.spawn(text(
                            &fonts,
                            msg("ending-seed").arg("seed", g.seed.to_string()),
                            12.,
                            PENCIL,
                        ));
                    });
            });
        });
}

fn summary(body: &mut ChildSpawnerCommands, fonts: &Fonts, assets: &AssetServer, g: &Game) {
    let s = &g.student;
    body.spawn(Node {
        column_gap: px(34),
        margin: UiRect::vertical(px(8)),
        ..default()
    })
    .with_children(|row| {
        for (icon, value) in [
            ("money", format!("€{}", s.money)),
            ("grades", s.grades.to_string()),
            ("social", s.social.to_string()),
            ("credits", s.ects.to_string()),
        ] {
            row.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(2),
                min_width: px(70),
                ..default()
            })
            .with_children(|stat| {
                stat.spawn((
                    ImageNode::new(assets.load(format!("ui/icons/{icon}.png"))).with_color(TAB),
                    Node {
                        width: px(24),
                        height: px(24),
                        ..default()
                    },
                ));
                stat.spawn(bold(fonts, value, 20., INK));
                stat.spawn(text(fonts, msg(format!("ending-stat-{icon}")), 12., PENCIL));
            });
        }
    });
}
