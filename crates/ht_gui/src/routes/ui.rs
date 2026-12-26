use super::{Action, ActionButton, Phase, Screen, Session, battle};
use bevy::picking::hover::Hovered;
use bevy::{prelude::*, ui::RelativeCursorPosition};
use ht_routes::Run;

pub(super) const GOLD: Color = Color::srgb(0.98, 0.79, 0.43);
pub(super) const PAPER: Color = Color::srgb(0.94, 0.95, 0.91);
pub(super) const MUTED: Color = Color::srgb(0.63, 0.73, 0.76);
pub(super) const BORDER: Color = Color::srgb(0.27, 0.38, 0.42);
const PANEL: Color = Color::srgba(0.055, 0.10, 0.13, 0.96);
const BUTTON: Color = Color::srgb(0.105, 0.19, 0.23);
const ACTIVE: Color = Color::srgb(0.21, 0.30, 0.27);

pub(super) use crate::state::Fonts as RouteFonts;

pub(super) fn load_fonts(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(RouteFonts {
        regular: assets.load("fonts/DejaVuSans.ttf"),
        bold: assets.load("fonts/DejaVuSans-Bold.ttf"),
    });
}

#[derive(Component)]
pub(super) struct Layout;

#[derive(Component)]
pub(super) struct Panel;

pub(super) fn render(
    mut commands: Commands,
    session: Res<Session>,
    fonts: Res<RouteFonts>,
    roots: Query<Entity, With<Layout>>,
    mut drawn: Local<Option<(u64, Vec2)>>,
    playback: Res<crate::battle_feedback::BattlePlayback>,
    window: Single<&Window>,
    poses: Res<ht_cards_view::animation::CardPoses>,
) {
    let size = Vec2::new(window.width(), window.height());
    if playback.busy() {
        return;
    }
    let key = (session.revision, size);
    if *drawn == Some(key) {
        return;
    }
    *drawn = Some(key);
    for root in &roots {
        commands.entity(root).despawn();
    }
    commands
        .spawn((Layout, absolute_fill(), Pickable::IGNORE))
        .with_children(|root| {
            let ui = Ui {
                fonts: &fonts,
                revision: session.revision,
            };
            match &session.screen {
                Screen::Country => country_picker(root, &ui, &session),
                Screen::Choose { .. } => {
                    panel(
                        root,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(16.),
                            bottom: Val::Px(22.),
                            width: Val::Px(282.),
                            ..default()
                        },
                        |card| {
                            ui.label(card, "Gare Centrale", 20., PAPER, true);
                            ui.label(
                                card,
                                "Click a stop on the map to set out.",
                                14.,
                                MUTED,
                                false,
                            );
                            for error in &session.recent {
                                ui.label(card, error, 13., GOLD, false);
                            }
                            ui.button(card, "Change country", Action::Menu, false);
                        },
                    );
                }
                Screen::Play(run) => {
                    if matches!(run.phase, Phase::Study) {
                        study(root, &ui, run, session.study_selection, size);
                        return;
                    }
                    hud(root, &ui, run);
                    if let Phase::Battle(active) = &run.phase {
                        battle::cards(root, &ui, run, active, size, &poses);
                    } else {
                        travel_status(root, &ui, run, &session.recent);
                        choice(root, &ui, run, &session.recent);
                    }
                }
            }
        });
}

pub(super) struct Ui<'a> {
    pub(super) fonts: &'a RouteFonts,
    pub(super) revision: u64,
}

impl Ui<'_> {
    pub(super) fn label(
        &self,
        parent: &mut ChildSpawnerCommands,
        text: impl Into<String>,
        size: f32,
        color: Color,
        bold: bool,
    ) {
        parent.spawn((
            Text::new(text),
            TextFont::from_font_size(size).with_font(if bold {
                self.fonts.bold.clone()
            } else {
                self.fonts.regular.clone()
            }),
            TextColor(color),
            Pickable::IGNORE,
        ));
    }

    fn button(
        &self,
        parent: &mut ChildSpawnerCommands,
        text: impl Into<String>,
        action: Action,
        active: bool,
    ) {
        parent
            .spawn((
                Hovered::default(),
                Pickable::default(),
                ActionButton {
                    action,
                    revision: self.revision,
                },
                Node {
                    border: UiRect::all(Val::Px(1.)),
                    padding: UiRect::axes(Val::Px(10.), Val::Px(6.)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(BORDER),
                BackgroundColor(if active { ACTIVE } else { BUTTON }),
            ))
            .with_children(|row| {
                self.label(row, text, 14., if active { GOLD } else { PAPER }, active)
            });
    }
}

fn absolute_fill() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.),
        height: Val::Percent(100.),
        ..default()
    }
}

fn panel(
    parent: &mut ChildSpawnerCommands,
    node: Node,
    body: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((
            Panel,
            RelativeCursorPosition::default(),
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(7.),
                padding: UiRect::all(Val::Px(14.)),
                border: UiRect::all(Val::Px(1.)),
                ..node
            },
            BorderColor::all(BORDER),
            BackgroundColor(PANEL),
        ))
        .with_children(body);
}

fn modal(root: &mut ChildSpawnerCommands, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    root.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..absolute_fill()
        },
        BackgroundColor(Color::srgba(0.025, 0.055, 0.065, 0.60)),
        GlobalZIndex(4),
    ))
    .with_children(|overlay| {
        panel(
            overlay,
            Node {
                width: Val::Px(690.),
                max_width: Val::Percent(93.),
                max_height: Val::Percent(96.),
                ..default()
            },
            body,
        );
    });
}

fn country_picker(root: &mut ChildSpawnerCommands, ui: &Ui, session: &Session) {
    root.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..absolute_fill()
        },
        BackgroundColor(Color::BLACK),
        GlobalZIndex(1000),
    ))
    .with_children(|menu| {
        crate::menu_screen::menu_panel(menu, |card| {
            let fonts = ui.fonts;
            crate::menu_screen::country_choices(
                card, fonts, session.country, session.deck_style, |_| true,
            );
            crate::run_chooser::run_button(
                card,
                fonts,
                crate::localization::msg("ui-start"),
                Some(crate::run_chooser::RunAction::Start),
                false,
            );
        })
    });
}

fn hud(root: &mut ChildSpawnerCommands, ui: &Ui, run: &Run) {
    root.spawn((
        Panel,
        RelativeCursorPosition::default(),
        Node {
            position_type: PositionType::Absolute,
            top: Val::ZERO,
            width: Val::Percent(100.),
            height: Val::Px(62.),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::horizontal(Val::Px(19.)),
            ..default()
        },
        BackgroundColor(PANEL),
        GlobalZIndex(12),
    ))
    .with_children(|bar| {
        ui.label(bar, run.current_stop(), 20., PAPER, true);
        ui.label(
            bar,
            format!(
                "Day {}  ·  {}  ·  {}",
                run.day(),
                run.time(),
                run.season().name()
            ),
            15.,
            GOLD,
            true,
        );
        ui.label(
            bar,
            format!(
                "€{}  ·  Composure {}/{}",
                run.money, run.composure, run.data.config.battle_composure
            ),
            14.,
            PAPER,
            false,
        );
    });
}

fn travel_status(root: &mut ChildSpawnerCommands, ui: &Ui, run: &Run, recent: &[String]) {
    panel(
        root,
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(22.),
            left: Val::Px(16.),
            width: Val::Px(282.),
            ..default()
        },
        |card| {
            if matches!(run.phase, Phase::Travel) {
                ui.label(card, "Click a stop on the map to move.", 14., MUTED, false);
                if run.rest_recovery() > 0 {
                    ui.button(
                        card,
                        format!(
                            "Rest at {} (+{})",
                            run.rest_place().name,
                            run.rest_recovery()
                        ),
                        Action::Rest,
                        false,
                    );
                } else {
                    ui.label(card, "Fully rested", 14., MUTED, false);
                }
            }
            let (season, turns) = run.next_season();
            ui.label(
                card,
                format!(
                    "{} in {turns} {}",
                    season.name(),
                    if turns == 1 { "turn" } else { "turns" }
                ),
                13.,
                GOLD,
                true,
            );
            ui.label(card, season.difficulty(), 12., MUTED, false);
            if let Some(last) = recent.last() {
                ui.label(card, last, 12., PAPER, false);
            }
        },
    );
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(17.),
            bottom: Val::Px(4.),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|attribution| {
        ui.label(
            attribution,
            "Map data © OpenStreetMap contributors",
            10.,
            PAPER,
            false,
        );
    });
}

fn study(
    root: &mut ChildSpawnerCommands,
    ui: &Ui,
    run: &Run,
    selection: usize,
    size: Vec2,
) {
    use crate::card_gallery::{self as gallery, Gallery, Group, MINT};
    use crate::cards::{CardView, render_card};
    use crate::localization::{content, msg};
    use crate::widgets::{bold, text};

    let options = run.study_options();
    let selected = selection.min(options.len().saturating_sub(1));
    let button = |action| ActionButton { action, revision: ui.revision };
    let fonts = ui.fonts;
    let gallery = Gallery { group: Group::Study, count: options.len(), selected, accent: MINT };
    root.spawn((gallery::backdrop(), Panel, RelativeCursorPosition::default(), GlobalZIndex(30)))
        .with_children(|panel| {
            gallery.show(
                panel,
                fonts,
                size,
                |header| {
                    header.spawn(bold(fonts, run.current_stop(), 26., GOLD));
                    let subtitle = if options.is_empty() { "study-maxed" } else { "study-preview" };
                    header.spawn(text(fonts, msg(subtitle), 15., PAPER));
                },
                |i| button(Action::InspectStudy(i)),
                |face, i| {
                    let id = &options[i];
                    let card = &run.data.cards[id];
                    render_card(
                        face, fonts, card, run.card(id), CardView::Upgrade(run.study_card(id)),
                        |body| {
                            body.spawn(text(fonts, content("card", id, "text", &card.text), 12., crate::palette::INK));
                        },
                    );
                },
                |buttons| {
                    if !options.is_empty() {
                        gallery::control(
                            buttons, fonts, msg("study-upgrade"),
                            Some(button(Action::Study(selected + 1))), Some(MINT),
                        );
                    }
                    let (current, next) = run.study_shield();
                    gallery::control(
                        buttons, fonts, msg("study-shield").arg("current", current).arg("next", next),
                        Some(button(Action::Study(0))), None,
                    );
                },
            );
        });
}

fn choice(
    root: &mut ChildSpawnerCommands,
    ui: &Ui,
    run: &Run,
    recent: &[String],
) {
    match &run.phase {
        Phase::Housing(shelter) => modal(root, |card| {
            ui.label(card, run.current_stop(), 24., PAPER, true);
            ui.label(card, format!("Win the negotiation to secure this bed for €{}. If you lose, your next rest is on the street.", shelter.price()), 14., MUTED, false);
            ui.button(card, "Negotiate for the bed", Action::Housing(true), true);
            ui.button(
                card,
                "Continue without the bed",
                Action::Housing(false),
                false,
            );
        }),
        Phase::Finished(won) => modal(root, |card| {
            ui.label(
                card,
                if *won {
                    "You graduated"
                } else {
                    "Thesis defence lost"
                },
                27.,
                GOLD,
                true,
            );
            ui.label(
                card,
                format!("{} stops in {} turns", run.visited, run.turns),
                15.,
                PAPER,
                false,
            );
            if let Some(last) = recent.last() {
                ui.label(card, last, 14., MUTED, false);
            }
            ui.button(card, "Choose another country", Action::Menu, true);
        }),
        _ => {}
    }
}
