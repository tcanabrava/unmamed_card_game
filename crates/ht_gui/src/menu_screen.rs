//! Quiet front-end screens; descriptions belong to the selected country only.
use crate::prelude::*;

pub(crate) fn exit_from_menu(chooser: Res<RunChooser>, mut exit: MessageWriter<AppExit>) {
    if chooser.quit {
        exit.write(AppExit::Success);
    }
}

fn flag(parent: &mut ChildSpawnerCommands, index: usize) {
    let colours = [
        [(0.12, 0.29, 0.38), (0.91, 0.78, 0.44), (0.16, 0.48, 0.49)],
        [(0.31, 0.21, 0.40), (0.81, 0.78, 0.66), (0.52, 0.32, 0.41)],
        [(0.16, 0.37, 0.30), (0.90, 0.67, 0.38), (0.27, 0.28, 0.44)],
        [(0.43, 0.19, 0.24), (0.72, 0.76, 0.78), (0.22, 0.31, 0.43)],
    ][index];
    parent
        .spawn((
            Node {
                width: Val::Px(120.),
                height: Val::Px(72.),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|f| {
            for (i, (r, g, b)) in colours.into_iter().enumerate() {
                f.spawn((
                    Node {
                        width: Val::Percent(100.),
                        height: Val::Percent(if i == 1 { 60. } else { 20. }),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(r, g, b)),
                    Pickable::IGNORE,
                ));
            }
            f.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(20.),
                    top: Val::Px(28.),
                    width: Val::Px(16.),
                    height: Val::Px(16.),
                    ..default()
                },
                UiTransform::from_rotation(Rot2::degrees(45.)),
                BackgroundColor(Color::srgb(0.96, 0.93, 0.81)),
                Pickable::IGNORE,
            ));
        });
}

pub(crate) fn country_choices(
    panel: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    selected_country: ht_core::game::Nationality,
    style: DeckStyle,
    available: impl Fn(ht_core::game::Nationality) -> bool,
) {
    panel.spawn(bold(fonts, msg("ui-select-your-country"), 28., INK));
    panel
        .spawn(Node {
            column_gap: Val::Px(12.),
            row_gap: Val::Px(12.),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|row| {
            for n in ht_core::game::Nationality::ALL {
                let selected = selected_country == n;
                row.spawn((
                    Node {
                        width: Val::Px(152.),
                        padding: UiRect::all(Val::Px(14.)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(14.),
                        border: UiRect::all(Val::Px(3.)),
                        border_radius: BorderRadius::all(Val::Px(8.)),
                        ..default()
                    },
                    BackgroundColor(if selected { PAPER_HOVER } else { CARD_FACE }),
                    BorderColor::all(if selected { INK } else { PAPER_BUTTON }),
                    RunAction::Nationality(n),
                ))
                .with_children(|card| {
                    card.spawn(bold(
                        fonts,
                        country_text(n, "country"),
                        18.,
                        if available(n) {
                            INK
                        } else {
                            PENCIL
                        },
                    ));
                    flag(card, n.index());
                });
            }
        });
    let n = selected_country;
    panel
        .spawn(Node {
            min_height: Val::Px(48.),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.),
            ..default()
        })
        .with_children(|info| {
            info.spawn(text(fonts, country_text(n, "description"), 15., INK));
            if !available(n) {
                info.spawn(text(
                    fonts,
                    msg("country-unlock").arg(
                        "country",
                        country_text(ht_core::game::Nationality::ALL[n.index() - 1], "country"),
                    ),
                    13.,
                    PENCIL,
                ));
            }
        });
    panel
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.),
            ..default()
        })
        .with_children(|deck| {
            deck.spawn(bold(fonts, msg("ui-starting-deck"), 18., TAB));
            deck.spawn(Node {
                column_gap: Val::Px(10.),
                row_gap: Val::Px(8.),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|buttons| {
                for option in DeckStyle::ALL {
                    run_button(
                        buttons,
                        fonts,
                        option.name(),
                        Some(RunAction::Deck(option)),
                        style == option,
                    );
                }
            });
            deck.spawn(text(fonts, style.hint(), 15., INK));
        });
}

fn country_picker(panel: &mut ChildSpawnerCommands, fonts: &Fonts, chooser: &RunChooser) {
    let n = chooser.nationality;
    country_choices(panel, fonts, n, chooser.deck_style, |n| chooser.progress.available(n));
    if chooser.building_maps && chooser.progress.completed > 0 {
        panel
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.),
                width: Val::Px(160.),
                ..default()
            })
            .with_children(|combo| {
                run_button(
                    combo,
                    fonts,
                    msg("difficulty-dropdown").arg("difficulty", chooser.selected.label()),
                    Some(RunAction::ToggleDifficulty),
                    false,
                );
                if chooser.difficulty_open {
                    for d in [
                        RunDifficulty::Easy,
                        RunDifficulty::Normal,
                        RunDifficulty::Hard,
                    ] {
                        run_button(
                            combo,
                            fonts,
                            d.label(),
                            chooser.available(d).then_some(RunAction::Select(d)),
                            chooser.selected == d,
                        );
                    }
                }
            });
    }
    if let Some(error) = chooser.error.as_ref().or(chooser.progress.error.as_ref()) {
        panel.spawn(text(fonts, error, 13., BAD_INK));
    }
    panel
        .spawn(Node {
            column_gap: Val::Px(12.),
            ..default()
        })
        .with_children(|buttons| {
            run_button(
                buttons,
                fonts,
                msg("ui-start"),
                chooser.progress.available(n).then_some(RunAction::Start),
                true,
            );
            run_button(buttons, fonts, msg("ui-back"), Some(RunAction::Cancel), false);
        });
}

pub(crate) fn render_run_chooser(
    mut commands: Commands,
    chooser: Res<RunChooser>,
    session: Res<SaveSession>,
    fonts: Option<Res<Fonts>>,
    assets: Option<Res<AssetServer>>,
    wardrobe: Option<Res<Wardrobe>>,
    state: Option<Res<UiState>>,
    roots: Query<Entity, With<RunChooserRoot>>,
) {
    if !chooser.is_changed() && (!chooser.open || !roots.is_empty()) {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    if !chooser.open {
        return;
    }
    let Some(fonts) = fonts else {
        return;
    };
    commands.spawn((RunChooserRoot,MapUiBlocker,GlobalZIndex(1000),Node {position_type:PositionType::Absolute,width:Val::Percent(100.),height:Val::Percent(100.),align_items:AlignItems::Center,justify_content:JustifyContent::Center,..default()},BackgroundColor(Color::BLACK)))
    .with_children(|root| {
        if let Some(assets) = &assets {
            // The city waits behind the menu.
            root.spawn((
                ImageNode {
                    color: Color::srgb(0.62, 0.62, 0.72),
                    image_mode: NodeImageMode::Stretch,
                    ..ImageNode::new(assets.load("battle/backgrounds/grund.png"))
                },
                Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), ..default() },
                Pickable::IGNORE,
            ));
        }
        menu_panel(root, |panel| {
            match chooser.page {
                MenuPage::Home => {
                    run_button(panel,&fonts,msg("ui-new-game"),Some(RunAction::NewGame),false);
                    run_button(panel,&fonts,msg("ui-credits"),Some(RunAction::Credits),false);
                    run_button(panel,&fonts,msg("ui-quit"),Some(RunAction::Quit),false);
                }
                MenuPage::Student => {
                    if let Some(wardrobe) = &wardrobe {
                        let effect = state.as_ref().and_then(|s| {
                            let rules = s.data.garments.as_ref()?;
                            Some(s.game.garment_effect(rules.get(&chooser.look.garment)?))
                        });
                        student_choices(panel, &fonts, assets.as_deref(), wardrobe, &chooser.look, effect);
                    }
                }
                MenuPage::NewGame => country_picker(panel,&fonts,&chooser),
                MenuPage::Credits => {
                    panel.spawn(bold(&fonts,msg("ui-credits"),28.,INK));
                    panel.spawn(text(&fonts,msg("ui-hostile-takeover-based-on-the-student-vs-system-board-game-for-the-university-of-luxembour"),16.,INK));
                    panel.spawn(text(&fonts,msg("ui-built-with-rust-and-bevy-map-data-openstreetmap-contributors-odbl-elevation-administration"),14.,PENCIL));
                    panel.spawn(text(&fonts,msg("ui-all-student-countries-and-flags-are-fictional"),13.,PENCIL));
                    run_button(panel,&fonts,msg("ui-back"),Some(RunAction::Cancel),false);
                }
                MenuPage::Resume => {
                    panel.spawn(bold(&fonts,msg("ui-resume"),28.,INK));
                    panel.spawn(text(&fonts,session.resume_label(),14.,PENCIL));
                    if let Some(error)=&chooser.error {panel.spawn(text(&fonts,error,13.,BAD_INK));}
                    run_button(panel,&fonts,msg("ui-resume"),session.has_save().then_some(RunAction::Resume),false);
                    run_button(panel,&fonts,msg("ui-back"),Some(RunAction::Cancel),false);
                }
            }
        });
    });
}

pub(crate) fn menu_panel(root: &mut ChildSpawnerCommands, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    root.spawn((ScrollablePanel,ScrollPosition::default(),Node {width:Val::Percent(90.),max_width:Val::Px(740.),max_height:Val::Percent(94.),padding:UiRect::all(Val::Px(22.)),border:UiRect::all(Val::Px(5.)),border_radius:BorderRadius::all(Val::Px(15.)),overflow:Overflow::scroll_y(),..default()},framed()))
        .with_children(|scroll| {scroll.spawn(Node {width:Val::Percent(100.),flex_direction:FlexDirection::Column,row_gap:Val::Px(24.),flex_shrink:0.,padding:UiRect::all(Val::Px(8.)),..default()}).with_children(body); });

}
