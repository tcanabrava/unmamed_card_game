//! The first turn of a new life. It starts close on the student, pulls back
//! until the city is far too big, and then offers one thing to do at a time.
//!
//! The stage follows from the game itself, so nothing about it is saved; a run
//! resumed after the story, and anyone who presses Escape, gets the full map.
use crate::prelude::*;
use ht_battle_view::ReducedMotion;
use ht_core::data::Objective;

/// Seconds to pull back from the student, and to come down to the rooms.
const PULL_BACK: f32 = 4.5;
const COME_DOWN: f32 = 1.6;
/// Closer than the player can go: the station fills the picture.
const CLOSE: f32 = 0.15;
/// How large the student is drawn: beside the station, and lost in the city.
const LARGE: f32 = 2.4;
const TINY: f32 = 0.4;
/// Size of the message, and of the die beside it.
const MESSAGE: Vec2 = Vec2::new(580., 178.);
const DOCK: f32 = 160.;
const GAP: f32 = 14.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opening {
    /// The story, beside the student.
    Station,
    /// The whole city, a friend's message and a die.
    City,
    /// Rolled: the rooms are what matters.
    Rooms,
    /// Arrived for the first time. The cards wait for the first fight.
    Viewing,
}

pub(crate) fn opening(state: &UiState) -> Option<Opening> {
    let game = &state.game;
    if state.skip_opening || game.nationality.is_none() || game.map_index != 0 || game.round != 1 {
        return None;
    }
    match game.phase {
        Phase::Bus if game.story_page < 3 => Some(Opening::Station),
        Phase::Bus => Some(Opening::City),
        Phase::Move { .. } => Some(Opening::Rooms),
        Phase::Node if !crate::story::met_someone(game) => Some(Opening::Viewing),
        _ => None,
    }
}

/// Nobody but the student is on the map yet.
pub(crate) fn city_is_nameless(state: &UiState) -> bool {
    matches!(opening(state), Some(Opening::Station | Opening::City))
}

/// The stops the first trip is about: those in reach that the chapter asks
/// for. Empty when there are none, and after the opening.
pub(crate) fn wanted_stops(state: &UiState) -> BTreeSet<String> {
    if opening(state) != Some(Opening::Rooms) {
        return default();
    }
    let map = state.game.map();
    if !matches!(map.objective.first(), Some(Objective::Housing { .. })) {
        return default();
    }
    state
        .game
        .destinations()
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| {
            map.node(id)
                .is_some_and(|n| matches!(n.kind.as_str(), "residence" | "cheap_residence"))
        })
        .collect()
}

/// Where the die stands during the opening: right of the message.
pub(crate) fn dock_place(state: &UiState) -> Option<Node> {
    matches!(opening(state), Some(Opening::City | Opening::Rooms)).then(|| Node {
        left: percent(50.),
        margin: UiRect::left(px((MESSAGE.x + GAP - DOCK) / 2.)),
        bottom: px(28.),
        ..default()
    })
}

/// One slow camera move.
struct Flight {
    from: (Vec2, f32, f32),
    to: (Vec2, f32, f32),
    seconds: f32,
    t: f32,
}

/// The camera's part of the opening.
#[derive(Resource)]
pub(crate) struct OpeningCamera {
    stage: Option<(u64, Opening)>,
    flight: Option<Flight>,
    /// Size of the student's piece, on top of what the map gives it.
    student: f32,
}

impl Default for OpeningCamera {
    fn default() -> Self {
        Self { stage: None, flight: None, student: 1. }
    }
}

impl OpeningCamera {
    pub fn flying(&self) -> bool {
        self.flight.is_some()
    }
    /// The message and the die wait until the city has been seen.
    pub fn ready(&self) -> bool {
        self.flight.is_none()
    }
}

pub(crate) struct OpeningPlugin;
impl Plugin for OpeningPlugin {
    fn build(&self, app: &mut App) {
        use ht_map_view::MapViewSystems as View;
        app.init_resource::<OpeningCamera>()
            .add_systems(
                Update,
                direct
                    .after(camera_control)
                    .before(View::DriveCamera)
                    .in_set(UiStage::Map),
            )
            .add_systems(Update, render.in_set(UiStage::Dialogs))
            .add_systems(
                PostUpdate,
                scale_student
                    .after(View::Markers)
                    .before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

/// As far away as the map fills the window, without showing where it ends.
fn whole_city(bounds: MapBounds, window: Vec2, student: Vec2, max_zoom: f32) -> (Vec2, f32) {
    let fits = ((bounds.max - bounds.min) / window).min_element();
    let zoom = (fits * 0.98).min(max_zoom);
    let half = window * zoom / 2.;
    (student.clamp(bounds.min + half, bounds.max - half), zoom)
}

/// Moves the camera through the stages; leaves it alone in between.
#[allow(clippy::too_many_arguments)]
fn direct(
    time: Res<Time>,
    state: Res<UiState>,
    chooser: Res<RunChooser>,
    terrain: Res<TerrainCache>,
    reduced: Option<Res<ReducedMotion>>,
    dice: Option<Res<Presentation>>,
    window: Single<&Window>,
    (keys, mouse): (Option<Res<ButtonInput<KeyCode>>>, Option<Res<ButtonInput<MouseButton>>>),
    mut opening_camera: ResMut<OpeningCamera>,
    mut cam: ResMut<CameraControl>,
) {
    let Some(bounds) = terrain.bounds.filter(|_| !chooser.open) else { return };
    let intro = &mut *opening_camera;
    let stage = opening(&state).map(|stage| (state.game.seed, stage));
    let Some(student) = state.game.map().node(&state.game.position) else { return };
    let student = map_point(student, &terrain);
    // The student stands a little above the middle; the words are below.
    let beside = |zoom: f32| student - Vec2::Y * 90. * zoom;
    if intro.stage != stage {
        // The die has to come to rest before the rooms show.
        if stage.is_some_and(|(_, s)| s == Opening::Rooms) && dice.is_some_and(|d| d.busy()) {
            return;
        }
        let before = std::mem::replace(&mut intro.stage, stage);
        let from = (cam.focus, cam.zoom, intro.student);
        let flight = |to, seconds| Some(Flight { from, to, seconds, t: 0. });
        intro.flight = match stage.map(|(_, stage)| stage) {
            Some(Opening::City) if before == Some((state.game.seed, Opening::Station)) => {
                let (focus, zoom) = whole_city(bounds, window.size(), student, cam.max_zoom);
                flight((focus, zoom, TINY), PULL_BACK)
            }
            Some(Opening::Rooms) => {
                let stops = wanted_stops(&state);
                let points: Vec<_> = std::iter::once(student)
                    .chain(stops.iter().filter_map(|id| {
                        state.game.map().node(id).map(|node| map_point(node, &terrain))
                    }))
                    .collect();
                let size = window.size();
                let clear = Rect::new(150., TOP + 90., size.x - 150., size.y - MESSAGE.y - 70.);
                let (focus, zoom) = crate::camera::frame(&points, clear, size, 1., 1.6);
                flight((focus, zoom, 1.), COME_DOWN)
            }
            _ => {
                if intro.student != 1. {
                    // Skipped half-way: back to the usual view at once.
                    (cam.zoom, cam.focus) = (1., beside(1.));
                }
                intro.student = 1.;
                None
            }
        };
        if reduced.is_some_and(|r| r.0)
            && let Some(flight) = &mut intro.flight
        {
            flight.t = 1.;
        }
    } else if intro.flight.is_some() {
        let pressed = keys.is_some_and(|k| k.get_just_pressed().next().is_some())
            || mouse.is_some_and(|m| m.get_just_pressed().next().is_some());
        if pressed && let Some(flight) = &mut intro.flight {
            flight.t = 1.;
        }
    }
    if stage.is_some_and(|(_, stage)| stage == Opening::Station) {
        (cam.zoom, cam.focus) = (CLOSE, beside(CLOSE));
        (cam.target, cam.zoom_target) = (None, None);
        intro.student = LARGE;
        return;
    }
    let Some(flight) = &mut intro.flight else { return };
    // A long first frame must not swallow the move.
    flight.t = (flight.t + time.delta_secs().min(0.05) / flight.seconds).min(1.);
    let t = flight.t * flight.t * (3. - 2. * flight.t);
    let mix = |a: f32, b: f32| (a.ln() + (b.ln() - a.ln()) * t).exp();
    cam.zoom = mix(flight.from.1, flight.to.1);
    // Straight on screen, not on the ground, or a far move would lurch.
    let along = if (flight.to.1 - flight.from.1).abs() > 0.01 {
        (cam.zoom - flight.from.1) / (flight.to.1 - flight.from.1)
    } else {
        t
    };
    cam.focus = flight.from.0.lerp(flight.to.0, along);
    (cam.target, cam.zoom_target) = (None, None);
    intro.student = mix(flight.from.2, flight.to.2);
    if flight.t >= 1. {
        intro.flight = None;
    }
}

/// The map draws every piece at one size on screen. Here the student starts
/// large and gets lost. The map sets its own size again every frame we do.
fn scale_student(
    intro: Res<OpeningCamera>,
    state: Res<UiState>,
    cache: Res<MapEntityCache>,
    groups: Query<&Children>,
    mut markers: Query<&mut Transform, With<MapMarker>>,
    mut scaled: Local<bool>,
) {
    let on = intro.student != 1.;
    if !on && !*scaled {
        return;
    }
    *scaled = on;
    let Some(group) = cache.nodes.get(&state.game.position).and_then(|(_, group)| groups.get(*group).ok()) else {
        return;
    };
    for child in group.iter() {
        if let Ok(mut transform) = markers.get_mut(child) {
            // At 1 this only marks it as changed, and the map restores it.
            transform.scale *= intro.student;
        }
    }
}

#[derive(Component)]
struct OpeningRoot;

/// The words under the student: the story, the friend's message, the hint.
fn render(
    mut commands: Commands,
    state: Res<UiState>,
    intro: Res<OpeningCamera>,
    chooser: Res<RunChooser>,
    fonts: Option<Res<Fonts>>,
    assets: Res<AssetServer>,
    dice: Option<Res<Presentation>>,
    roots: Query<Entity, With<OpeningRoot>>,
    mut previous: Local<Option<(u64, &'static str, bool)>>,
) {
    let Some(fonts) = fonts else { return };
    let game = &state.game;
    let rolling = dice.is_some_and(|d| d.busy());
    let words = match opening(&state) {
        _ if chooser.open || !intro.ready() => None,
        Some(Opening::Station) if game.story_page == 0 => Some("arrival-0"),
        Some(Opening::Station) => Some("arrival-1"),
        Some(Opening::City) => Some("arrival-2"),
        // The message stays while the die rolls.
        Some(Opening::Rooms) if rolling => Some("arrival-2"),
        Some(Opening::Rooms) if wanted_stops(&state).is_empty() => Some("opening-far"),
        Some(Opening::Rooms) => Some("opening-rooms"),
        _ => None,
    };
    let story = matches!(opening(&state), Some(Opening::Station));
    let key = words.map(|words| (game.seed, words, story));
    if *previous == key {
        return;
    }
    *previous = key;
    for root in &roots {
        commands.entity(root).despawn();
    }
    let (Some(words), Some(nationality)) = (words, game.nationality) else { return };
    let picture = match words {
        "arrival-0" => None,
        "arrival-1" => Some("ui/pawns/housing_office.png"),
        _ => Some("ui/places/friend.png"),
    };
    // Alone in the middle, or sharing it with the die.
    let left = if story { MESSAGE.x / 2. } else { (MESSAGE.x + GAP + DOCK) / 2. };
    commands
        .spawn((
            OpeningRoot,
            MapUiBlocker,
            GlobalZIndex(20),
            Node {
                position_type: PositionType::Absolute,
                left: percent(50.),
                margin: UiRect::left(px(-left)),
                bottom: px(28.),
                width: px(MESSAGE.x),
                min_height: px(MESSAGE.y),
                border: UiRect::all(px(4.)),
                border_radius: BorderRadius::all(px(12.)),
                ..default()
            },
            framed(),
        ))
        .with_children(|card| {
            if let Some(picture) = picture {
                let size = if words == "arrival-1" { [120., 120.] } else { [62., 72.] };
                card.spawn((
                    ImageNode::new(assets.load(picture)),
                    Node {
                        width: px(size[0]),
                        height: px(size[1]),
                        flex_shrink: 0.,
                        margin: UiRect { left: px(20.), ..default() },
                        align_self: AlignSelf::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            }
            card.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(8.),
                padding: UiRect { left: px(20.), right: px(20.), top: px(0.), bottom: px(14.) },
                flex_grow: 1.,
                flex_basis: px(0.),
                ..default()
            })
            .with_children(|page| {
                tab(page, &fonts, msg(format!("{words}-speaker")), TAB);
                page.spawn(bold(&fonts, msg(format!("{words}-title")), 22., INK));
                let body = msg(format!("{words}-body"))
                    .arg("barriers", country_text(nationality, "description"))
                    .arg("money", game.student.money);
                page.spawn((text(&fonts, body, 16., INK), Node { flex_grow: 1., ..default() }));
                if !story {
                    return;
                }
                if words == "arrival-1" {
                    page.spawn(text(&fonts, msg("arrival-1-note"), 11., PENCIL));
                }
                page.spawn(Node { column_gap: px(12.), align_items: AlignItems::Center, ..default() })
                    .with_children(|row| {
                        primary_button(row, &fonts, msg(format!("{words}-action")), UiAction::StoryNext);
                        if words == "arrival-1" {
                            button(row, &fonts, msg("ui-back"), Some(UiAction::StoryBack));
                        }
                        if words == "arrival-0" {
                            row.spawn(text(&fonts, msg("opening-skip"), 12., PENCIL));
                        }
                    });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_core::game::Nationality;

    fn new_life(seed: u64) -> UiState {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data");
        let data = Arc::new(GameData::load(data).unwrap());
        crate::playtest::state_for(Game::new_campaign(data, seed, Nationality::Avelune).unwrap())
    }

    #[test]
    fn one_thing_at_a_time() {
        let mut state = new_life(1867);
        assert_eq!(opening(&state), Some(Opening::Station));
        assert!(!state.dispatch(UiAction::RollBus));
        state.dispatch(UiAction::StoryNext);
        assert_eq!((opening(&state), state.game.story_page), (Some(Opening::Station), 1));
        // The friend's message is not another page: it comes with the die.
        state.dispatch(UiAction::StoryNext);
        assert_eq!((opening(&state), state.game.story_page), (Some(Opening::City), 3));
        assert!(city_is_nameless(&state));
        assert!(wanted_stops(&state).is_empty());
        assert!(state.dispatch(UiAction::RollBus));
        assert_eq!(opening(&state), Some(Opening::Rooms));
        assert!(!city_is_nameless(&state));
        assert_eq!(state.game.round, 1);
    }

    #[test]
    fn the_city_fills_the_window_wherever_the_student_stands() {
        let bounds = MapBounds { min: Vec2::new(-2000., -3000.), max: Vec2::new(2800., 3000.) };
        for window in [Vec2::new(1280., 720.), Vec2::new(900., 1400.)] {
            for student in [Vec2::ZERO, bounds.min, bounds.max] {
                let (focus, zoom) = whole_city(bounds, window, student, 3.5);
                let half = window * zoom / 2.;
                assert!(zoom > 1. && (focus - half).cmpge(bounds.min).all());
                assert!((focus + half).cmple(bounds.max).all());
            }
        }
    }

    #[test]
    fn only_rooms_in_reach_are_pointed_out_and_everything_stays_open() {
        let mut found = 0;
        for seed in 0..20 {
            let mut state = new_life(seed);
            state.game.story_page = 3;
            state.game.roll_bus().unwrap();
            let reach: BTreeSet<_> = state.game.destinations().into_iter().map(|(id, _)| id).collect();
            let rooms = wanted_stops(&state);
            assert!(rooms.is_subset(&reach));
            found += usize::from(!rooms.is_empty());
        }
        assert!(found > 10, "a first roll usually reaches a room, here {found} of 20");
    }

    #[test]
    fn escape_a_resumed_run_and_the_second_round_have_the_whole_map() {
        let mut state = new_life(1867);
        state.skip_opening = true;
        assert_eq!(opening(&state), None);
        state.skip_opening = false;
        state.game.story_page = 3;
        state.game.round = 2;
        assert_eq!(opening(&state), None);
        // A new life starts over.
        state.skip_opening = true;
        let next = new_life(3).game;
        state.replace_run(next);
        assert_eq!(opening(&state), Some(Opening::Station));
    }
}
