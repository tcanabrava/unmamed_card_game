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

fn country_picker(panel: &mut ChildSpawnerCommands, fonts: &Fonts, chooser: &RunChooser) {
    panel.spawn(bold(fonts, "Select your Country", 28., TEXT));
    panel
        .spawn(Node {
            column_gap: Val::Px(12.),
            row_gap: Val::Px(12.),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|row| {
            for n in ht_core::game::Nationality::ALL {
                let selected = chooser.nationality == n;
                row.spawn((
                    Node {
                        width: Val::Px(152.),
                        padding: UiRect::all(Val::Px(14.)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(14.),
                        border: UiRect::all(Val::Px(2.)),
                        border_radius: BorderRadius::all(Val::Px(8.)),
                        ..default()
                    },
                    BackgroundColor(if selected { BUTTON_HOVER } else { BUTTON }),
                    BorderColor::all(if selected { GOLD } else { BUTTON }),
                    RunAction::Nationality(n),
                ))
                .with_children(|card| {
                    card.spawn(bold(
                        fonts,
                        n.profile().country.clone(),
                        18.,
                        if chooser.progress.available(n) {
                            TEXT
                        } else {
                            DIM
                        },
                    ));
                    flag(card, n.index());
                });
            }
        });
    let n = chooser.nationality;
    panel
        .spawn(Node {
            min_height: Val::Px(78.),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.),
            ..default()
        })
        .with_children(|info| {
            info.spawn(text(fonts, n.profile().description.clone(), 15., TEXT));
            if !chooser.progress.available(n) {
                info.spawn(text(
                    fonts,
                    format!(
                        "Complete {} to unlock.",
                        ht_core::game::Nationality::ALL[n.index() - 1]
                            .profile()
                            .country
                    ),
                    13.,
                    GOLD,
                ));
            }
        });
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
                    &format!("{}  ▾", chooser.selected.label()),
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
        panel.spawn(text(fonts, error, 13., BAD));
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
                "Start",
                chooser.progress.available(n).then_some(RunAction::Start),
                false,
            );
            run_button(buttons, fonts, "Back", Some(RunAction::Cancel), false);
        });
}

pub(crate) fn render_run_chooser(
    mut commands: Commands,
    chooser: Res<RunChooser>,
    session: Res<SaveSession>,
    fonts: Option<Res<Fonts>>,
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
        root.spawn((ScrollablePanel,ScrollPosition::default(),Node {width:Val::Percent(90.),max_width:Val::Px(680.),max_height:Val::Percent(90.),overflow:Overflow::scroll_y(),..default()}))
        .with_children(|scroll| {scroll.spawn(Node {width:Val::Percent(100.),flex_direction:FlexDirection::Column,row_gap:Val::Px(28.),flex_shrink:0.,padding:UiRect::all(Val::Px(8.)),..default()}).with_children(|panel| {
            match chooser.page {
                MenuPage::Home => {
                    run_button(panel,&fonts,"New Game",Some(RunAction::NewGame),false);
                    run_button(panel,&fonts,"Credits",Some(RunAction::Credits),false);
                    run_button(panel,&fonts,"Quit",Some(RunAction::Quit),false);
                }
                MenuPage::NewGame => country_picker(panel,&fonts,&chooser),
                MenuPage::Credits => {
                    panel.spawn(bold(&fonts,"Credits",28.,TEXT));
                    panel.spawn(text(&fonts,"Hostile Takeover\nBased on the Student vs System board game for the University of Luxembourg.",16.,TEXT));
                    panel.spawn(text(&fonts,"Built with Rust and Bevy.\nMap data © OpenStreetMap contributors (ODbL).\nElevation: Administration du cadastre et de la topographie, Luxembourg (CC0).\nType: DejaVu Sans (DejaVu / Bitstream Vera licence).",14.,DIM));
                    panel.spawn(text(&fonts,"All student countries and flags are fictional.",13.,DIM));
                    run_button(panel,&fonts,"Back",Some(RunAction::Cancel),false);
                }
                MenuPage::Resume => {
                    panel.spawn(bold(&fonts,"Resume",28.,TEXT));
                    panel.spawn(text(&fonts,session.resume_label(),14.,DIM));
                    if let Some(error)=&chooser.error {panel.spawn(text(&fonts,error,13.,BAD));}
                    run_button(panel,&fonts,"Resume",session.has_save().then_some(RunAction::Resume),false);
                    run_button(panel,&fonts,"Back",Some(RunAction::Cancel),false);
                }
            }
        });});
    });
}
