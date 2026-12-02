use super::{Action, ActionButton, Phase, Screen, Session, battle};
use bevy::picking::hover::Hovered;
use bevy::{prelude::*, ui::RelativeCursorPosition};
use ht_core::game::Nationality;
use ht_routes::{Encounter, Kind, ROUTES, Route, Run};

pub(super) const GOLD: Color = Color::srgb(0.98, 0.79, 0.43);
pub(super) const PAPER: Color = Color::srgb(0.94, 0.95, 0.91);
pub(super) const MUTED: Color = Color::srgb(0.63, 0.73, 0.76);
pub(super) const BORDER: Color = Color::srgb(0.27, 0.38, 0.42);
const PANEL: Color = Color::srgba(0.055, 0.10, 0.13, 0.96);
const BUTTON: Color = Color::srgb(0.105, 0.19, 0.23);
const ACTIVE: Color = Color::srgb(0.21, 0.30, 0.27);

#[derive(Resource)]
pub(super) struct RouteFonts {
    pub(super) regular: Handle<Font>,
    pub(super) bold: Handle<Font>,
}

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
    mut drawn: Local<u64>,
) {
    if *drawn == session.revision {
        return;
    }
    *drawn = session.revision;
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
                Screen::Choose { country, preview } => {
                    itinerary(root, &ui, &ROUTES[*preview], None);
                    route_picker(root, &ui, *country, *preview, &session.recent);
                }
                Screen::Play(run) => {
                    hud(root, &ui, run);
                    if let Phase::Battle(active) = &run.phase {
                        battle::cards(root, &ui, run, active);
                    } else {
                        itinerary(root, &ui, run.route, Some(run));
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
            let fonts = crate::state::Fonts {
                regular: ui.fonts.regular.clone(),
                bold: ui.fonts.bold.clone(),
            };
            crate::menu_screen::country_choices(card, &fonts, session.country, |_| true);
            crate::run_chooser::run_button(
                card,
                &fonts,
                crate::localization::msg("ui-start"),
                Some(crate::run_chooser::RunAction::Start),
                false,
            );
        })
    });
}

fn route_picker(
    root: &mut ChildSpawnerCommands,
    ui: &Ui,
    country: Nationality,
    preview: usize,
    messages: &[String],
) {
    panel(
        root,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(16.),
            left: Val::Px(16.),
            width: Val::Px(278.),
            ..default()
        },
        |card| {
            ui.label(
                card,
                format!("{} · Gare Centrale", country.profile().country),
                13.,
                GOLD,
                true,
            );
            ui.label(card, "Choose a route", 24., PAPER, true);
            for (index, route) in ROUTES.iter().enumerate() {
                ui.button(card, route.name, Action::Preview(index), index == preview);
            }
            ui.button(card, "Start this route", Action::Start, true);
            ui.button(card, "Change country", Action::Menu, false);
            for message in messages {
                ui.label(card, message, 13., GOLD, false);
            }
        },
    );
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

fn itinerary(root: &mut ChildSpawnerCommands, ui: &Ui, route: &Route, run: Option<&Run>) {
    let active = run.is_some_and(|run| matches!(run.phase, Phase::Travel));
    panel(
        root,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(if run.is_some() { 76. } else { 16. }),
            right: Val::Px(16.),
            width: Val::Px(279.),
            ..default()
        },
        |list| {
            ui.label(list, route.name, 18., PAPER, true);
            ui.label(list, "START  ·  GARE CENTRALE", 11., MUTED, true);
            for (index, stop) in route.stops.iter().enumerate() {
                let visited = run.map_or(0, |run| run.visited);
                let kind = match stop.kind {
                    Kind::Housing(_) => "Rest",
                    Kind::Study => "Study",
                    Kind::Fight(Encounter::Boss) => "Boss",
                    Kind::Fight(_) => "Battle",
                };
                let text = format!("{:02}  {}", index + 1, stop.name);
                if active && index == visited {
                    ui.button(list, text, Action::Advance, true);
                } else {
                    let color = if index < visited { MUTED } else { PAPER };
                    list.spawn((
                        Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(4.),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|row| {
                        ui.label(row, text, 12., color, false);
                        ui.label(
                            row,
                            kind,
                            11.,
                            if kind == "Boss" { GOLD } else { MUTED },
                            false,
                        );
                    });
                }
            }
        },
    );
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
                if let Some(next) = run.next_stop() {
                    ui.button(
                        card,
                        format!("Advance · {}", next.name),
                        Action::Advance,
                        true,
                    );
                }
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

fn choice(root: &mut ChildSpawnerCommands, ui: &Ui, run: &Run, recent: &[String]) {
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
        Phase::Study => modal(root, |card| {
            ui.label(card, run.current_stop(), 24., PAPER, true);
            ui.button(
                card,
                "Prepare for the boss · +3 opening shield",
                Action::Study(0),
                true,
            );
            for (index, id) in run.study_options().iter().enumerate() {
                let power = run.card(id).power;
                ui.button(
                    card,
                    format!(
                        "Upgrade {} · {power} → {}",
                        run.data.cards[id].name,
                        power + 1
                    ),
                    Action::Study(index + 1),
                    false,
                );
            }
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
