//! Bevy front-end (milestone 2).
//!
//! During a run the only view is the city map. Everything else is drawn on
//! top of it: the HUD at the top, the hand at the bottom, the turn panel and
//! log on the right, and encounters / draft / exam / ending in a panel over
//! the map.
//!
//! The UI is rebuilt from scratch whenever the game state changes (and on
//! window resize). That keeps it simple: the `Game` is the only source of
//! truth, and the UI never has to be kept in sync by hand.

use bevy::picking::prelude::{PointerButton, PointerOut, PointerOver, PointerPress};
use bevy::prelude::*;
use hostile_takeover::data::{CardKind, Effect, GameData, Map};
use hostile_takeover::game::{Game, Phase};
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const TOP: f32 = 64.0;
const BOTTOM: f32 = 196.0;
const RIGHT: f32 = 400.0;
const LOG_KEEP: usize = 300;

/// Developer options, mainly for automated screenshots.
#[derive(Default)]
pub struct GuiOptions {
    /// Save a screenshot of the window to this file, then quit.
    pub screenshot: Option<String>,
    /// Let the bot make this many moves before showing the game.
    pub bot_steps: usize,
    /// The `assets/` folder (fonts, data).
    pub assets: std::path::PathBuf,
}

pub fn run(data: Arc<GameData>, seed: u64, options: GuiOptions) {
    let mut game = Game::new(data.clone(), seed);
    let mut bot_rng = hostile_takeover::rng::Rng::new(seed ^ 0xB07);
    for _ in 0..options.bot_steps {
        if !hostile_takeover::bot::step(&mut game, &mut bot_rng) {
            break;
        }
    }
    let mut state = UiState {
        game,
        data,
        dirty: true,
        log: VecDeque::new(),
        selected: Vec::new(),
        last_size: Vec2::ZERO,
    };
    state.pull_log();

    let mut app = App::new();
    app
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: options.assets.to_string_lossy().into_owned(),
            ..default()
        }).set(WindowPlugin {
            primary_window: Some(Window {
                title: "Hostile Takeover".into(),
                resolution: (1600u32, 960u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(state)
        .insert_resource(Weather::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (handle_clicks, handle_keys, handle_hover, rebuild_ui, draw_map_edges, draw_weather).chain());
    if let Some(path) = options.screenshot {
        app.insert_resource(DevScreenshot { path, frame: 0 }).add_systems(Update, dev_screenshot);
    }
    app.run();
}

#[derive(Resource)]
struct DevScreenshot {
    path: String,
    frame: u32,
}

/// Waits for fonts and layout to settle, saves one screenshot, then quits.
fn dev_screenshot(mut commands: Commands, mut shot: ResMut<DevScreenshot>, mut exit: MessageWriter<AppExit>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    shot.frame += 1;
    if shot.frame == 90 {
        let _ = std::fs::remove_file(&shot.path);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(shot.path.clone()));
    }
    if shot.frame > 90 && std::path::Path::new(&shot.path).exists() && shot.frame > 120 {
        exit.write(AppExit::Success);
    }
}

// ------------------------------------------------------------ resources --

#[derive(Resource)]
struct UiState {
    game: Game,
    data: Arc<GameData>,
    dirty: bool,
    log: VecDeque<String>,
    /// Hand indices of modifiers selected for the next encounter roll.
    selected: Vec<usize>,
    last_size: Vec2,
}

#[derive(Resource)]
struct Fonts {
    regular: Handle<Font>,
    bold: Handle<Font>,
}

#[derive(Component)]
struct UiRoot;

#[derive(Component, Clone, Debug)]
enum UiAction {
    RollBus,
    Hand(usize),
    Travel(String),
    NodeOption(usize),
    Pass,
    Flee,
    Draft(usize),
    Answer(usize),
    NewGame,
}

/// Background colours for clickable things.
#[derive(Component)]
struct Hoverable {
    base: Color,
    hover: Color,
}

impl UiState {
    fn pull_log(&mut self) {
        for line in self.game.drain_log() {
            for l in line.lines() {
                self.log.push_back(l.to_string());
            }
        }
        while self.log.len() > LOG_KEEP {
            self.log.pop_front();
        }
    }

    fn dispatch(&mut self, action: UiAction) {
        let result = match action {
            UiAction::RollBus => self.game.roll_bus(),
            UiAction::Hand(i) => self.hand_click(i),
            UiAction::Travel(n) => self.game.travel(&n),
            UiAction::NodeOption(i) => self.game.choose_option(i),
            UiAction::Pass => self.game.encounter_pass(),
            UiAction::Flee => self.game.encounter_flee(),
            UiAction::Draft(i) => self.game.choose_draft(i),
            UiAction::Answer(i) => self.game.exam_answer(i),
            UiAction::NewGame => {
                self.game = Game::new(self.data.clone(), time_seed());
                self.log.clear();
                Ok(())
            }
        };
        if let Err(e) = result {
            self.log.push_back(format!("✗ {e}"));
        }
        self.pull_log();
        // Hand indices shift whenever cards are played or drawn.
        if !matches!(self.game.phase, Phase::Encounter(_)) {
            self.selected.clear();
        }
        self.selected.retain(|i| *i < self.game.hand.len());
        self.dirty = true;
    }

    fn hand_click(&mut self, i: usize) -> Result<(), String> {
        match &self.game.phase {
            Phase::Bus => self.game.play_card(i),
            Phase::Encounter(_) => {
                let card = &self.data.cards[self.game.hand.get(i).ok_or("No such card.")?];
                if card.kind == CardKind::Modifier {
                    if card.roll_bonus == 0 {
                        return Err("That card only helps the bus.".into());
                    }
                    if let Some(pos) = self.selected.iter().position(|s| *s == i) {
                        self.selected.remove(pos);
                    } else if self.selected.len() >= self.data.config.max_modifiers {
                        return Err(format!("At most {} modifiers per roll.", self.data.config.max_modifiers));
                    } else {
                        self.selected.push(i);
                    }
                    Ok(())
                } else {
                    let mods = if card.kind == CardKind::Help { Vec::new() } else { self.selected.clone() };
                    self.selected.clear();
                    self.game.encounter_play(i, &mods)
                }
            }
            _ => Err("Cards can't be played right now.".into()),
        }
    }
}

fn time_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}

// --------------------------------------------------------------- systems --

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.insert_resource(Fonts {
        regular: assets.load("fonts/DejaVuSans.ttf"),
        bold: assets.load("fonts/DejaVuSans-Bold.ttf"),
    });
}

/// Finds the nearest entity (self or ancestor) that has component `C`.
fn find_up<C: Component>(mut e: Entity, with: &Query<&C>, parents: &Query<&ChildOf>) -> Option<Entity> {
    for _ in 0..16 {
        if with.get(e).is_ok() {
            return Some(e);
        }
        e = parents.get(e).ok()?.parent();
    }
    None
}

fn handle_clicks(
    mut clicks: MessageReader<PointerPress>,
    actions: Query<&UiAction>,
    parents: Query<&ChildOf>,
    mut state: ResMut<UiState>,
) {
    // One action per frame: the UI is rebuilt right after, so later clicks
    // this frame would point at stale buttons.
    let mut action = None;
    for click in clicks.read() {
        if click.button != PointerButton::Primary || action.is_some() {
            continue;
        }
        if let Some(e) = find_up(click.entity, &actions, &parents) {
            action = actions.get(e).ok().cloned();
        }
    }
    if let Some(a) = action {
        state.dispatch(a);
    }
}

fn handle_keys(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<UiState>) {
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    let digit = digits.iter().position(|k| keys.just_pressed(*k));
    let action = match &state.game.phase {
        Phase::Bus if keys.just_pressed(KeyCode::Space) => Some(UiAction::RollBus),
        Phase::Encounter(_) if keys.just_pressed(KeyCode::KeyP) => Some(UiAction::Pass),
        Phase::Encounter(_) if keys.just_pressed(KeyCode::KeyF) => Some(UiAction::Flee),
        Phase::Node => digit.map(UiAction::NodeOption),
        Phase::Draft { .. } => digit.map(UiAction::Draft),
        Phase::FinalExam(_) => digit.map(UiAction::Answer),
        Phase::GameOver { .. } if keys.just_pressed(KeyCode::KeyN) => Some(UiAction::NewGame),
        _ => None,
    };
    if let Some(a) = action {
        state.dispatch(a);
    }
}

fn handle_hover(
    mut over: MessageReader<PointerOver>,
    mut out: MessageReader<PointerOut>,
    hoverables: Query<&Hoverable>,
    parents: Query<&ChildOf>,
    mut colors: Query<(&Hoverable, &mut BackgroundColor)>,
) {
    for ev in out.read() {
        if let Some(e) = find_up(ev.entity, &hoverables, &parents)
            && let Ok((h, mut bg)) = colors.get_mut(e) {
                bg.0 = h.base;
            }
    }
    for ev in over.read() {
        if let Some(e) = find_up(ev.entity, &hoverables, &parents)
            && let Ok((h, mut bg)) = colors.get_mut(e) {
                bg.0 = h.hover;
            }
    }
}

// --------------------------------------------------------------- palette --

struct Palette {
    background: Color,
    accent: Color,
}

fn palette(season: &str) -> Palette {
    match season {
        "summer" => Palette { background: Color::srgb(0.16, 0.25, 0.19), accent: Color::srgb(0.98, 0.80, 0.30) },
        "autumn" => Palette { background: Color::srgb(0.24, 0.15, 0.10), accent: Color::srgb(0.95, 0.55, 0.20) },
        "winter" => Palette { background: Color::srgb(0.11, 0.15, 0.23), accent: Color::srgb(0.70, 0.85, 1.00) },
        "spring" => Palette { background: Color::srgb(0.15, 0.22, 0.17), accent: Color::srgb(0.98, 0.62, 0.78) },
        _ => Palette { background: Color::srgb(0.12, 0.12, 0.12), accent: Color::WHITE },
    }
}

fn node_color(kind: &str) -> Color {
    match kind {
        "hub" => Color::srgb(0.55, 0.60, 0.70),
        "friend" => Color::srgb(0.40, 0.75, 0.45),
        "bridge" => Color::srgb(0.80, 0.20, 0.20),
        "bar" => Color::srgb(0.65, 0.40, 0.80),
        "restaurant" => Color::srgb(0.90, 0.55, 0.25),
        "job" => Color::srgb(0.45, 0.55, 0.65),
        "university" => Color::srgb(0.30, 0.55, 0.95),
        "residence" => Color::srgb(0.25, 0.70, 0.70),
        "cheap_residence" => Color::srgb(0.25, 0.50, 0.50),
        "abandoned" => Color::srgb(0.50, 0.45, 0.40),
        _ => Color::srgb(0.6, 0.6, 0.6),
    }
}

const PANEL: Color = Color::srgba(0.06, 0.06, 0.08, 0.92);
const BUTTON: Color = Color::srgb(0.20, 0.22, 0.28);
const BUTTON_HOVER: Color = Color::srgb(0.30, 0.34, 0.44);
const DIM: Color = Color::srgb(0.55, 0.55, 0.60);
const TEXT: Color = Color::srgb(0.93, 0.93, 0.93);
const GOOD: Color = Color::srgb(0.45, 0.85, 0.45);
const BAD: Color = Color::srgb(0.95, 0.40, 0.35);

// ---------------------------------------------------------------- layout --

/// Maps the JSON map coordinates into the free area of the window.
struct MapLayout {
    min: Vec2,
    scale: f32,
    offset: Vec2,
}

impl MapLayout {
    fn new(map: &Map, size: Vec2) -> Self {
        let area_min = Vec2::new(90.0, TOP + 50.0);
        let area_max = Vec2::new(size.x - RIGHT - 90.0, size.y - BOTTOM - 60.0);
        let mut min = Vec2::splat(f32::MAX);
        let mut max = Vec2::splat(f32::MIN);
        for n in &map.nodes {
            let p = Vec2::from(n.pos);
            min = min.min(p);
            max = max.max(p);
        }
        let span = (max - min).max(Vec2::ONE);
        let area = (area_max - area_min).max(Vec2::ONE);
        let scale = (area.x / span.x).min(area.y / span.y);
        let offset = area_min + (area - span * scale) / 2.0;
        MapLayout { min, scale, offset }
    }

    /// Screen position (UI pixels, y down).
    fn screen(&self, pos: [f32; 2]) -> Vec2 {
        (Vec2::from(pos) - self.min) * self.scale + self.offset
    }
}

/// UI pixels (y down, origin top-left) → 2D world (y up, origin centre).
fn to_world(p: Vec2, size: Vec2) -> Vec2 {
    Vec2::new(p.x - size.x / 2.0, size.y / 2.0 - p.y)
}

// -------------------------------------------------------------- widgets --

fn text(fonts: &Fonts, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont::from_font_size(size).with_font(fonts.regular.clone()),
        TextColor(color),
        Pickable::IGNORE,
    )
}

fn bold(fonts: &Fonts, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont::from_font_size(size).with_font(fonts.bold.clone()),
        TextColor(color),
        Pickable::IGNORE,
    )
}

fn button(p: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, action: Option<UiAction>) {
    let enabled = action.is_some();
    let mut e = p.spawn((
        Node {
            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(if enabled { BUTTON } else { Color::srgb(0.13, 0.13, 0.15) }),
    ));
    e.with_child(text(fonts, label, 15.0, if enabled { TEXT } else { DIM }));
    if let Some(a) = action {
        e.insert((a, Hoverable { base: BUTTON, hover: BUTTON_HOVER }));
    }
}

fn effects_text(effects: &[Effect]) -> String {
    let parts: Vec<String> = effects
        .iter()
        .map(|e| match e {
            Effect::Money { amount } => format!("{}€{}", sign(*amount), amount.abs()),
            Effect::Grades { amount } => format!("{amount:+} grades"),
            Effect::Social { amount } => format!("{amount:+} social"),
            Effect::Ects { amount } => format!("{amount:+} ECTS"),
            Effect::Resolve { amount } => format!("{amount:+} resolve"),
            Effect::Draw { amount } => format!("draw {amount}"),
            Effect::Bus { amount } => format!("{amount:+} bus"),
            Effect::Rent { amount } => format!("rent {amount:+}"),
            Effect::SetHousing { tier, .. } => format!("housing: {tier}"),
            Effect::SpawnEnemy { .. } => "enemy appears".into(),
            Effect::MoveTo { .. } => "moves you".into(),
            Effect::Raid => "raid".into(),
        })
        .collect();
    if parts.is_empty() { "nothing".into() } else { parts.join(", ") }
}

fn sign(n: i32) -> &'static str {
    if n < 0 { "−" } else { "+" }
}

fn pips(filled: i32, total: i32, on: char, off: char) -> String {
    (0..total.max(filled)).map(|i| if i < filled { on } else { off }).collect()
}

/// One card. `action` makes it clickable; `highlight` draws a coloured border.
fn card_widget(
    p: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    id: &str,
    action: Option<UiAction>,
    highlight: Option<Color>,
) {
    let card = &state.data.cards[id];
    let base = match card.kind {
        CardKind::Action => Color::srgb(0.14, 0.20, 0.34),
        CardKind::Help => Color::srgb(0.13, 0.30, 0.18),
        CardKind::Modifier => Color::srgb(0.28, 0.16, 0.34),
    };
    let base = if action.is_some() { base } else { base.with_alpha(0.45) };
    let hover = base.lighter(0.08);
    let kind_line = match card.kind {
        CardKind::Action => format!("d20 ≥ {}", card.difficulty),
        CardKind::Help => "HELP — no roll".into(),
        CardKind::Modifier => {
            let mut v = Vec::new();
            if card.roll_bonus != 0 {
                v.push(format!("roll {:+}", card.roll_bonus));
            }
            if card.bus_bonus != 0 {
                v.push(format!("bus {:+}", card.bus_bonus));
            }
            v.join(" · ")
        }
    };
    let mut e = p.spawn((
        Node {
            width: Val::Px(158.0),
            height: Val::Px(BOTTOM - 24.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(8.0)),
            row_gap: Val::Px(4.0),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(base),
        BorderColor::all(highlight.unwrap_or(Color::srgba(1.0, 1.0, 1.0, 0.15))),
    ));
    e.with_children(|c| {
        c.spawn(bold(fonts, card.name.clone(), 14.0, TEXT));
        c.spawn(bold(fonts, kind_line, 12.0, Color::srgb(0.95, 0.85, 0.5)));
        c.spawn(text(fonts, card.text.clone(), 11.0, Color::srgb(0.80, 0.80, 0.82)));
        if let Some(g) = &card.good {
            c.spawn(text(fonts, format!("✓ {}", effects_text(&g.effects)), 11.0, GOOD));
        }
        if let Some(b) = &card.bad {
            c.spawn(text(fonts, format!("✗ {}", effects_text(&b.effects)), 11.0, BAD));
        }
    });
    if let Some(a) = action {
        e.insert((a, Hoverable { base, hover }));
    }
}

// ------------------------------------------------------------ rebuild UI --

#[allow(clippy::too_many_arguments)]
fn rebuild_ui(
    mut commands: Commands,
    mut state: ResMut<UiState>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    roots: Query<Entity, With<UiRoot>>,
    mut clear: ResMut<ClearColor>,
) {
    let Some(fonts) = fonts else { return };
    let size = Vec2::new(window.width(), window.height());
    if !state.dirty && size == state.last_size {
        return;
    }
    state.dirty = false;
    state.last_size = size;
    for r in &roots {
        commands.entity(r).despawn();
    }

    let pal = palette(&state.game.season().id);
    clear.0 = pal.background;
    let state = &*state;

    commands
        .spawn((
            UiRoot,
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            map_nodes(root, &fonts, state, size, &pal);
            hud(root, &fonts, state, &pal);
            side_panel(root, &fonts, state, size);
            hand(root, &fonts, state);
            overlay(root, &fonts, state, size, &pal);
        });
}

fn hud(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, pal: &Palette) {
    let g = &state.game;
    let met = if g.objective_met() { "  ✓ goal met" } else { "" };
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            height: Val::Px(TOP),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: UiRect::horizontal(Val::Px(16.0)),
            row_gap: Val::Px(4.0),
            ..default()
        },
        BackgroundColor(PANEL),
    ))
    .with_children(|h| {
        h.spawn(bold(fonts, g.status(), 18.0, pal.accent));
        h.spawn(text(fonts, format!("{} — Goal: {}{met}", g.map().name, g.objective_text()), 14.0, TEXT));
    });
}

fn map_nodes(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, size: Vec2, pal: &Palette) {
    let g = &state.game;
    let map = g.map();
    let layout = MapLayout::new(map, size);
    let reachable: BTreeSet<String> = g.destinations().into_iter().map(|(n, _)| n).collect();
    let moving = matches!(g.phase, Phase::Move { .. });

    for n in &map.nodes {
        let p = layout.screen(n.pos);
        let can_go = moving && reachable.contains(&n.id);
        let mut tags: Vec<(String, Color)> = Vec::new();
        if g.student.home.as_deref() == Some(n.id.as_str()) {
            tags.push(("⌂ home".into(), GOOD));
        }
        if map.exit == n.id {
            tags.push(("⚑ exit".into(), pal.accent));
        }
        if g.police == n.id {
            tags.push(("POLICE".into(), Color::srgb(0.45, 0.65, 1.0)));
        }
        if g.politician == n.id {
            tags.push(("politician".into(), Color::srgb(0.95, 0.75, 0.40)));
        }
        if let Some(e) = g.node_enemies.get(&n.id) {
            tags.push((state.data.enemies[e].name.clone(), BAD));
        }
        if let Some(l) = g.laws.get(&n.id) {
            tags.push((format!("law: {}", state.data.laws[&l.law].name), Color::srgb(0.85, 0.85, 0.5)));
        }

        let here = g.position == n.id;
        let dot = 30.0;
        let base_bg = if can_go { Color::srgba(1.0, 1.0, 1.0, 0.07) } else { Color::NONE };
        let mut e = root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(p.x - 80.0),
                top: Val::Px(p.y - dot / 2.0 - 4.0),
                width: Val::Px(160.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(4.0)),
                row_gap: Val::Px(2.0),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(base_bg),
        ));
        e.with_children(|c| {
            let ring = if here {
                Color::WHITE
            } else if can_go {
                pal.accent
            } else {
                Color::srgba(0.0, 0.0, 0.0, 0.6)
            };
            let fill = node_color(&n.kind);
            let fill = if moving && !can_go { fill.with_alpha(0.35) } else { fill };
            c.spawn((
                Node {
                    width: Val::Px(dot),
                    height: Val::Px(dot),
                    border: UiRect::all(Val::Px(if here || can_go { 4.0 } else { 2.0 })),
                    border_radius: BorderRadius::all(Val::Px(dot / 2.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(fill),
                BorderColor::all(ring),
                Pickable::IGNORE,
            ))
            .with_children(|d| {
                if here {
                    d.spawn(bold(fonts, "●", 12.0, Color::WHITE));
                }
            });
            c.spawn((
                Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
                Pickable::IGNORE,
            ))
            .with_child(bold(fonts, n.name.clone(), 12.0, if moving && !can_go { DIM } else { TEXT }));
            for (t, col) in tags {
                c.spawn((
                    Node { padding: UiRect::axes(Val::Px(5.0), Val::Px(1.0)), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
                    Pickable::IGNORE,
                ))
                .with_child(bold(fonts, t, 11.0, col));
            }
        });
        if can_go {
            e.insert((
                UiAction::Travel(n.id.clone()),
                Hoverable { base: base_bg, hover: Color::srgba(1.0, 1.0, 1.0, 0.25) },
            ));
        }
    }
}

fn side_panel(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, size: Vec2) {
    let g = &state.game;
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(0.0),
            top: Val::Px(TOP),
            width: Val::Px(RIGHT),
            bottom: Val::Px(BOTTOM),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(12.0)),
            row_gap: Val::Px(8.0),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(PANEL),
    ))
    .with_children(|p| {
        match &g.phase {
            Phase::Bus => {
                p.spawn(bold(fonts, "Your turn", 18.0, TEXT));
                p.spawn(text(fonts, format!("You are at {}.", g.node_name(&g.position)), 14.0, TEXT));
                if g.student.bus_bonus != 0 {
                    p.spawn(text(fonts, format!("Next bus roll {:+}", g.student.bus_bonus), 14.0, DIM));
                }
                button(p, fonts, "Roll the bus  [Space]", Some(UiAction::RollBus));
                p.spawn(text(fonts, "Help cards and bus cards can be played before rolling.", 12.0, DIM));
            }
            Phase::Move { steps } => {
                p.spawn(bold(fonts, format!("Travel up to {steps} stop(s)"), 18.0, TEXT));
                p.spawn(text(fonts, "Click a highlighted stop on the map.", 14.0, DIM));
                button(p, fonts, "Stay here", Some(UiAction::Travel(g.position.clone())));
            }
            Phase::Node => {
                p.spawn(bold(fonts, g.node_name(&g.position), 18.0, TEXT));
                for (i, o) in g.node_options().iter().enumerate() {
                    let label = format!("{}. {}", i + 1, o.label);
                    button(p, fonts, &label, o.available.then_some(UiAction::NodeOption(i)));
                }
            }
            _ => {
                p.spawn(text(fonts, "See the panel on the map.", 14.0, DIM));
            }
        }
        p.spawn(text(
            fonts,
            format!(
                "Deck {} · Discard {} · The System holds {} card(s)",
                g.deck.draw.len(),
                g.deck.discard.len(),
                g.system_hand.len()
            ),
            12.0,
            DIM,
        ));

        // Log: newest at the bottom, as many lines as roughly fit.
        p.spawn(bold(fonts, "What happened", 14.0, DIM));
        let lines = (((size.y - TOP - BOTTOM) * 0.55) / 17.0).max(4.0) as usize;
        let start = state.log.len().saturating_sub(lines);
        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(1.0), ..default() })
            .with_children(|l| {
                for line in state.log.iter().skip(start) {
                    let color = if line.starts_with('✗') {
                        BAD
                    } else if line.starts_with("──") || line.starts_with("══") {
                        DIM
                    } else {
                        TEXT
                    };
                    l.spawn(text(fonts, line.clone(), 12.0, color));
                }
            });
    });
}

fn hand(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState) {
    let g = &state.game;
    let intent = match &g.phase {
        Phase::Encounter(enc) => Some(enc.intent.clone()),
        _ => None,
    };
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            bottom: Val::Px(0.0),
            height: Val::Px(BOTTOM),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(Val::Px(12.0)),
            column_gap: Val::Px(8.0),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.95)),
    ))
    .with_children(|h| {
        h.spawn(Node { flex_direction: FlexDirection::Column, width: Val::Px(70.0), ..default() })
            .with_children(|c| {
                c.spawn(bold(fonts, "HAND", 14.0, DIM));
                c.spawn(text(fonts, format!("{}/{}", g.hand.len(), state.data.config.hand_max), 14.0, DIM));
            });
        for (i, id) in g.hand.iter().enumerate() {
            let card = &state.data.cards[id];
            let playable = match &g.phase {
                Phase::Bus => card.kind == CardKind::Help || card.bus_bonus != 0,
                Phase::Encounter(_) => card.kind != CardKind::Modifier || card.roll_bonus != 0,
                _ => false,
            };
            let highlight = if state.selected.contains(&i) {
                Some(Color::srgb(1.0, 0.85, 0.2))
            } else if intent.as_ref().is_some_and(|it| card.counters.contains(it)) {
                Some(GOOD)
            } else {
                None
            };
            card_widget(h, fonts, state, id, playable.then_some(UiAction::Hand(i)), highlight);
        }
    });
}

fn overlay(root: &mut ChildSpawnerCommands, fonts: &Fonts, state: &UiState, size: Vec2, pal: &Palette) {
    let g = &state.game;
    let width = 620.0_f32.min(size.x - RIGHT - 40.0);
    let panel = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(((size.x - RIGHT) - width) / 2.0),
        top: Val::Px(TOP + 24.0),
        width: Val::Px(width),
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(18.0)),
        row_gap: Val::Px(10.0),
        border: UiRect::all(Val::Px(2.0)),
        border_radius: BorderRadius::all(Val::Px(12.0)),
        ..default()
    };
    let bundle = (panel, BackgroundColor(Color::srgb(0.05, 0.05, 0.07)), BorderColor::all(pal.accent), GlobalZIndex(10));

    match &g.phase {
        Phase::Encounter(enc) => {
            let enemy = &state.data.enemies[&enc.enemy];
            let intent = &state.data.enemy_cards[&enc.intent];
            root.spawn(bundle).with_children(|p| {
                p.spawn(bold(fonts, format!("⚔ {}", enemy.name), 24.0, BAD));
                p.spawn(text(fonts, enemy.text.clone(), 13.0, DIM));
                p.spawn(bold(
                    fonts,
                    format!(
                        "Resolve {}    Patience {}",
                        pips(enc.resolve.max(0), enemy.resolve, '■', '□'),
                        pips(enc.patience.max(0), enemy.patience, '●', '○')
                    ),
                    16.0,
                    TEXT,
                ));
                p.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(Val::Px(10.0)),
                        row_gap: Val::Px(4.0),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.25, 0.08, 0.08)),
                ))
                .with_children(|i| {
                    i.spawn(bold(fonts, format!("Intent: “{}”", intent.name), 16.0, TEXT));
                    i.spawn(text(fonts, intent.text.clone(), 13.0, TEXT));
                    i.spawn(bold(fonts, format!("If not blocked: {}", effects_text(&intent.effects)), 13.0, BAD));
                });
                if let Some(r) = &enc.last_roll {
                    let mut s = format!("Last roll: d20 {}", r.roll);
                    if r.modifiers != 0 {
                        s += &format!(" {:+} mods", r.modifiers);
                    }
                    if r.counter {
                        s += &format!(" {:+} counter", state.data.config.counter_bonus);
                    }
                    if let Some(m) = &r.system_modifier {
                        s += &format!(" {:+} System", state.data.system_cards[m].amount);
                    }
                    s += &format!(" = {} vs {}", r.total, r.difficulty);
                    p.spawn(bold(fonts, s, 18.0, if r.success { GOOD } else { BAD }));
                }
                if !state.selected.is_empty() {
                    let names: Vec<String> =
                        state.selected.iter().map(|i| state.data.cards[&g.hand[*i]].name.clone()).collect();
                    p.spawn(text(fonts, format!("Modifiers selected: {}", names.join(", ")), 13.0, Color::srgb(1.0, 0.85, 0.2)));
                }
                p.spawn(text(
                    fonts,
                    "Click modifiers (purple) to select them, then click an action card to roll. Green border = counters the intent.",
                    12.0,
                    DIM,
                ));
                p.spawn(Node { column_gap: Val::Px(10.0), ..default() }).with_children(|b| {
                    button(b, fonts, "Say nothing  [P]", Some(UiAction::Pass));
                    button(b, fonts, "Run away  [F]", Some(UiAction::Flee));
                });
            });
        }
        Phase::Draft { choices } => {
            root.spawn(bundle).with_children(|p| {
                p.spawn(bold(fonts, "Chapter cleared!", 24.0, pal.accent));
                p.spawn(text(fonts, "Choose one card to take with you.", 14.0, TEXT));
                p.spawn(Node { column_gap: Val::Px(10.0), ..default() }).with_children(|r| {
                    for (i, c) in choices.iter().enumerate() {
                        card_widget(r, fonts, state, c, Some(UiAction::Draft(i)), None);
                    }
                });
            });
        }
        Phase::FinalExam(exam) => {
            let cfg = &state.data.config.final_exam;
            root.spawn(bundle).with_children(|p| {
                p.spawn(bold(fonts, cfg.name.clone(), 22.0, pal.accent));
                p.spawn(text(
                    fonts,
                    format!(
                        "The Jury — resolve {}  patience {}",
                        pips(exam.resolve.max(0), cfg.resolve, '■', '□'),
                        pips(exam.patience.max(0), cfg.patience, '●', '○')
                    ),
                    15.0,
                    TEXT,
                ));
                p.spawn(bold(fonts, format!("“{}”", exam.question), 18.0, TEXT));
                for (i, o) in exam.options.iter().enumerate() {
                    button(p, fonts, &format!("{}. {}", i + 1, o), Some(UiAction::Answer(i)));
                }
                p.spawn(text(fonts, "Only one of these really happened. Do you remember?", 12.0, DIM));
            });
        }
        Phase::GameOver { cause, text: ending } => {
            let won = *cause == hostile_takeover::data::EndingCause::Graduated;
            root.spawn(bundle).with_children(|p| {
                p.spawn(bold(fonts, cause.title().to_uppercase(), 30.0, if won { GOOD } else { BAD }));
                let line = if won {
                    format!("After {} rounds, our student made it.", g.round)
                } else {
                    format!("After {} rounds, our student gave it all up.", g.round)
                };
                p.spawn(text(fonts, line, 16.0, TEXT));
                p.spawn(bold(fonts, ending.clone(), 18.0, TEXT));
                p.spawn(text(fonts, format!("Seed {}", g.seed), 12.0, DIM));
                button(p, fonts, "New game  [N]", Some(UiAction::NewGame));
            });
        }
        _ => {}
    }
}

// --------------------------------------------------------------- gizmos --

fn draw_map_edges(mut gizmos: Gizmos, state: Res<UiState>, window: Single<&Window>) {
    let size = Vec2::new(window.width(), window.height());
    let g = &state.game;
    let map = g.map();
    let layout = MapLayout::new(map, size);
    let reachable: BTreeSet<String> = g.destinations().into_iter().map(|(n, _)| n).collect();
    for [a, b] in &map.edges {
        let (Some(na), Some(nb)) = (map.node(a), map.node(b)) else { continue };
        let pa = to_world(layout.screen(na.pos), size);
        let pb = to_world(layout.screen(nb.pos), size);
        let lit = reachable.contains(a) && reachable.contains(b);
        let color = if lit { Color::srgba(1.0, 1.0, 1.0, 0.75) } else { Color::srgba(1.0, 1.0, 1.0, 0.25) };
        gizmos.line_2d(pa, pb, color);
    }
}

/// Falling snow / leaves / petals, depending on the season.
#[derive(Resource, Default)]
struct Weather {
    particles: Vec<(Vec2, f32, f32)>,
    seed: u32,
}

impl Weather {
    fn rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
}

fn draw_weather(mut gizmos: Gizmos, mut weather: ResMut<Weather>, state: Res<UiState>, time: Res<Time>, window: Single<&Window>) {
    let size = Vec2::new(window.width(), window.height());
    let (color, radius, speed, count) = match state.game.season().id.as_str() {
        "winter" => (Color::srgba(1.0, 1.0, 1.0, 0.8), 2.5, 40.0, 140),
        "autumn" => (Color::srgba(0.95, 0.55, 0.15, 0.7), 3.5, 35.0, 50),
        "spring" => (Color::srgba(1.0, 0.70, 0.85, 0.7), 2.5, 25.0, 60),
        _ => (Color::srgba(1.0, 0.95, 0.6, 0.25), 1.5, 8.0, 30),
    };
    while weather.particles.len() < count {
        let p = Vec2::new(weather.rand() * size.x, weather.rand() * size.y);
        let s = speed * (0.6 + weather.rand() * 0.8);
        let ph = weather.rand() * std::f32::consts::TAU;
        weather.particles.push((p, s, ph));
    }
    weather.particles.truncate(count);
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let map_right = size.x - RIGHT;
    for (p, s, ph) in weather.particles.iter_mut() {
        p.y += *s * dt;
        p.x += (t + *ph).sin() * 12.0 * dt;
        if p.y > size.y - BOTTOM {
            p.y = TOP;
        }
        if p.x < map_right && p.y > TOP {
            gizmos.circle_2d(to_world(*p, size), radius, color);
        }
    }
}
