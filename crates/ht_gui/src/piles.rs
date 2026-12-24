//! Visible piles, with a read-only browser that never reads hidden draw-pile identities.
use crate::prelude::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PileView {
    Draw,
    Discard,
}
#[derive(Resource, Default)]
pub(crate) struct PileBrowser {
    pub open: Option<PileView>,
    pub consume_keys: bool,
    selected: usize,
}
impl PileBrowser {
    pub fn preview(pile: Option<&str>) -> Self {
        Self {
            open: pile.map(|p| {
                if p == "discard" {
                    PileView::Discard
                } else {
                    PileView::Draw
                }
            }),
            ..default()
        }
    }
}
#[derive(Component, Clone, Copy)]
pub(crate) enum PileAction {
    Open(PileView),
    Select(usize),
    Close,
}
#[derive(Component)]
pub(crate) struct PileRoot;
pub(crate) fn readable_cards(game: &Game, pile: PileView) -> Vec<String> {
    match pile {
        PileView::Draw => game.revealed_draw_cards().to_vec(),
        PileView::Discard => game.deck.discard.iter().rev().cloned().collect(),
    }
}
const STACK: Vec2 = Vec2::new(94., 118.);
const INSET: Vec2 = Vec2::new(18., 22.);

pub(crate) fn pile_center(size: Vec2, pile: PileView) -> Vec2 {
    let offset = INSET + STACK * 0.5;
    let x = if pile == PileView::Draw { offset.x } else { size.x - RIGHT - offset.x };
    Vec2::new(x, size.y - offset.y)
}

pub(crate) fn pile_stacks(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState) {
    for (pile, label, count, left) in [
        (
            PileView::Draw,
            msg("ui-draw"),
            state.game.deck.draw.len(),
            true,
        ),
        (
            PileView::Discard,
            msg("ui-discard"),
            state.game.deck.discard.len(),
            false,
        ),
    ] {
        root.spawn((
            PileAction::Open(pile),
            Node {
                position_type: PositionType::Absolute,
                left: if left { Val::Px(INSET.x) } else { Val::Auto },
                right: if left {
                    Val::Auto
                } else {
                    Val::Px(RIGHT + INSET.x)
                },
                bottom: Val::Px(INSET.y),
                width: Val::Px(STACK.x),
                height: Val::Px(STACK.y),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(2.)),
                border_radius: BorderRadius::all(Val::Px(8.)),
                row_gap: Val::Px(8.),
                ..default()
            },
            BackgroundColor(if left {
                Color::srgb(0.075, 0.12, 0.18)
            } else {
                CARD_FACE
            }),
            BorderColor::all(Color::srgb(0.65, 0.57, 0.35)),
            Hoverable {
                base: if left {
                    Color::srgb(0.075, 0.12, 0.18)
                } else {
                    CARD_FACE
                },
                hover: if left {
                    BUTTON_HOVER
                } else {
                    Color::srgb(1., 0.98, 0.85)
                },
            },
        ))
        .with_children(|stack| {
            for offset in [4., 8.] {
                stack.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(offset),
                        right: Val::Px(-offset),
                        top: Val::Px(-offset),
                        bottom: Val::Px(offset),
                        border: UiRect::all(Val::Px(1.)),
                        border_radius: BorderRadius::all(Val::Px(8.)),
                        ..default()
                    },
                    BorderColor::all(Color::srgb(0.45, 0.44, 0.4)),
                    ZIndex(-1),
                    Pickable::IGNORE,
                ));
            }
            stack.spawn(bold(fonts, label, 12., if left { GOLD } else { INK }));
            stack.spawn(bold(
                fonts,
                count.to_string(),
                27.,
                if left { TEXT } else { INK },
            ));
            if matches!(state.game.phase, Phase::Encounter(_)) {
                return;
            }
            stack.spawn(text(
                fonts,
                match pile {
                    PileView::Draw if !state.game.revealed_draw_cards().is_empty() => {
                        msg("ui-peek-available")
                    }
                    PileView::Draw => msg("ui-face-down"),
                    PileView::Discard => state
                        .game
                        .deck
                        .discard
                        .last()
                        .map(|id| content("card", id, "name", &state.data.cards[id].name))
                        .unwrap_or_else(|| msg("ui-empty")),
                },
                11.,
                DIM,
            ));
        });
    }
}
pub(crate) fn handle_pile_clicks(
    mut presses: MessageReader<PointerPress>,
    actions: Query<&PileAction>,
    parents: Query<&ChildOf>,
    mut browser: ResMut<PileBrowser>,
    chooser: Res<RunChooser>,
    state: Res<UiState>,
    presentation: Option<Res<Presentation>>,
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
) {
    if playback.is_some_and(|p| p.busy() || p.rehearsal.is_some())
        || chooser.open
        || story_active(&state.game)
        || presentation.is_some_and(|p| p.busy())
    {
        presses.clear();
        return;
    }
    for event in presses.read() {
        if event.button != PointerButton::Primary {
            continue;
        }
        if let Some(entity) = find_up(event.entity, &actions, &parents)
            && let Ok(action) = actions.get(entity)
        {
            match *action {
                PileAction::Open(pile) => {
                    browser.open = Some(pile);
                    browser.selected = 0;
                }
                PileAction::Select(i) => browser.selected = i,
                PileAction::Close => browser.open = None,
            }
            browser.consume_keys = true;
            break;
        }
    }
}
fn pile_button(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: impl Into<UiText>,
    action: PileAction,
) {
    parent
        .spawn((
            action,
            Node {
                padding: UiRect::all(Val::Px(10.)),
                border_radius: BorderRadius::all(Val::Px(5.)),
                ..default()
            },
            BackgroundColor(BUTTON),
            Hoverable {
                base: BUTTON,
                hover: BUTTON_HOVER,
            },
        ))
        .with_child(text(fonts, label, 14., TEXT));
}
pub(crate) fn render_pile_browser(
    mut commands: Commands,
    mut browser: ResMut<PileBrowser>,
    state: Res<UiState>,
    fonts: Option<Res<Fonts>>,
    roots: Query<Entity, With<PileRoot>>,
    mut identity: Local<Option<(u64, usize)>>,
    mut previous: Local<String>,
) {
    let Some(fonts) = fonts else { return };
    let key = (state.game.seed, Arc::as_ptr(&state.data) as usize);
    if identity.is_some() && *identity != Some(key) {
        browser.open = None;
    }
    *identity = Some(key);
    let signature = format!(
        "{:?}",
        (
            browser.open,
            browser.selected,
            key,
            state.game.deck.draw.len(),
            &state.game.deck.discard,
            state.game.revealed_draw_cards()
        )
    );
    if *previous == signature {
        return;
    }
    *previous = signature;
    for e in &roots {
        commands.entity(e).despawn();
    }
    let Some(pile) = browser.open else { return };
    let cards = readable_cards(&state.game, pile);
    let title = msg(if pile == PileView::Draw {
        "pile-draw-title"
    } else {
        "pile-discard-title"
    })
    .arg(
        "count",
        if pile == PileView::Draw {
            state.game.deck.draw.len()
        } else {
            cards.len()
        },
    );
    commands
        .spawn((
            PileRoot,
            MapUiBlocker,
            GlobalZIndex(600),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0., 0., 0., 0.92)),
        ))
        .with_children(|root| {
            root.spawn((
                ScrollablePanel,
                ScrollPosition::default(),
                Node {
                    width: Val::Px(840.),
                    max_width: Val::Percent(94.),
                    max_height: Val::Percent(92.),
                    overflow: Overflow::scroll_y(),
                    padding: UiRect::all(Val::Px(24.)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(16.),
                    ..default()
                },
                BackgroundColor(PANEL),
            ))
            .with_children(|panel| {
                panel.spawn(bold(&fonts, title, 24., GOLD));
                if cards.is_empty() {
                    panel.spawn(text(
                        &fonts,
                        if pile == PileView::Draw {
                            msg("ui-face-down-play-a-peek-card-to-see-what-s-coming")
                        } else {
                            msg("ui-nothing-discarded-yet")
                        },
                        18.,
                        TEXT,
                    ));
                } else {
                    if pile == PileView::Draw {
                        panel.spawn(text(
                            &fonts,
                            msg("pile-revealed").arg("count", cards.len()),
                            14.,
                            DIM,
                        ));
                    }
                    card_browser(
                        panel,
                        |list| {
                            for (i, id) in cards.iter().enumerate() {
                                pile_button(
                                    list,
                                    &fonts,
                                    msg("numbered-choice").arg("number", i + 1).arg(
                                        "choice",
                                        content("card", id, "name", &state.data.cards[id].name),
                                    ),
                                    PileAction::Select(i),
                                );
                            }
                        },
                        |face| {
                            let index = browser.selected.min(cards.len() - 1);
                            card_face(face, &fonts, &state, &cards[index]);
                        },
                    );
                }
                pile_button(
                    panel,
                    &fonts,
                    msg("ui-back-to-the-table-esc"),
                    PileAction::Close,
                );
            });
        });
}

pub(crate) fn card_browser(
    panel: &mut ChildSpawnerCommands,
    list: impl FnOnce(&mut ChildSpawnerCommands),
    face: impl FnOnce(&mut ChildSpawnerCommands),
) {
    panel
        .spawn(Node {
            column_gap: Val::Px(24.),
            flex_wrap: FlexWrap::Wrap,
            row_gap: Val::Px(12.),
            flex_shrink: 0.,
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                ScrollablePanel,
                ScrollPosition::default(),
                Node {
                    width: Val::Px(360.),
                    max_height: Val::Px(360.),
                    overflow: Overflow::scroll_y(),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.),
                    flex_shrink: 0.,
                    ..default()
                },
            ))
            .with_children(list);
            row.spawn((
                Node {
                    width: Val::Px(CARD_W),
                    height: Val::Px(CARD_H),
                    border_radius: BorderRadius::all(Val::Px(14.)),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    flex_shrink: 0.,
                    ..default()
                },
                BackgroundColor(CARD_FACE),
                Pickable::IGNORE,
            ))
            .with_children(face);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draw_browser_never_returns_hidden_cards_and_discard_is_read_only() {
        let data = Arc::new(
            GameData::load(std::path::Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/data"
            )))
            .unwrap(),
        );
        let mut game = Game::new(data, 1867);
        assert!(!game.deck.draw.is_empty());
        assert!(readable_cards(&game, PileView::Draw).is_empty());
        game.deck.discard.push("polite_excuse".into());
        let before = serde_json::to_value(game.snapshot().unwrap()).unwrap();
        assert_eq!(
            readable_cards(&game, PileView::Discard),
            vec!["polite_excuse"]
        );
        assert_eq!(
            serde_json::to_value(game.snapshot().unwrap()).unwrap(),
            before
        );
    }
}
