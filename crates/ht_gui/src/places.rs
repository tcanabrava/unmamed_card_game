//! A fog-aware destination finder, sorted by gameplay stop distance.
use crate::prelude::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum PlaceFilter {
    #[default]
    All,
    Housing,
    Study,
    Work,
    Food,
    Transport,
}
impl PlaceFilter {
    const ALL: [Self; 6] = [
        Self::All,
        Self::Housing,
        Self::Study,
        Self::Work,
        Self::Food,
        Self::Transport,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Housing => "Housing",
            Self::Study => "Study",
            Self::Work => "Work",
            Self::Food => "Food & bars",
            Self::Transport => "Transport",
        }
    }
    fn matches(self, kind: &str) -> bool {
        match self {
            Self::All => kind != "street",
            Self::Housing => matches!(
                kind,
                "residence" | "cheap_residence" | "friend" | "abandoned"
            ),
            Self::Study => kind == "university",
            Self::Work => kind == "job",
            Self::Food => matches!(kind, "restaurant" | "bar"),
            Self::Transport => kind == "hub",
        }
    }
}
#[derive(Debug, Default)]
pub(crate) struct PlaceFinder {
    pub filter: PlaceFilter,
    pub page: usize,
    pub focus: Option<String>,
}

#[derive(Debug)]
pub(crate) struct PlaceEntry {
    pub id: String,
    pub label: String,
    pub stops: u32,
    pub reachable: bool,
    pub known: bool,
    pub threat: bool,
}

pub(crate) fn find_places(
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
) -> Vec<PlaceEntry> {
    let game = &state.game;
    let distances = game.travel_distances();
    let allowance = if let Phase::Move { steps } = game.phase {
        Some(steps)
    } else {
        None
    };
    let mut entries = Vec::new();
    for node in &game.map().nodes {
        let Some(&stops) = distances.get(&node.id) else {
            continue;
        };
        let p = map_point(node, terrain);
        let known = exploration.known(p);
        let reachable = allowance.is_some_and(|steps| stops <= steps);
        if known {
            if !state.finder.filter.matches(&node.kind) {
                continue;
            }
        } else if state.finder.filter != PlaceFilter::All || !reachable {
            continue;
        }
        let label = if known {
            format!("{} {}", place_badge(&node.kind), node.name)
        } else {
            "[?] Unexplored stop".into()
        };
        let threat = exploration.visible(p)
            && (game.node_enemies.contains_key(&node.id) || game.police == node.id);
        entries.push(PlaceEntry {
            id: node.id.clone(),
            label,
            stops,
            reachable,
            known,
            threat,
        });
    }
    entries.sort_by(|a, b| {
        (!a.reachable, a.stops, &a.label, &a.id).cmp(&(!b.reachable, b.stops, &b.label, &b.id))
    });
    entries
}

pub(crate) fn chip(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: &str,
    action: Option<UiAction>,
    active: bool,
) {
    let base = if active {
        Color::srgb(0.05, 0.32, 0.35)
    } else {
        BUTTON
    };
    let mut entity = parent.spawn((
        Node {
            padding: UiRect::axes(Val::Px(7.), Val::Px(4.)),
            border_radius: BorderRadius::all(Val::Px(5.)),
            ..default()
        },
        BackgroundColor(base),
    ));
    entity.with_child(text(
        fonts,
        label,
        12.,
        if active {
            PLAYER_COLOR
        } else if action.is_some() {
            TEXT
        } else {
            DIM
        },
    ));
    if let Some(action) = action {
        entity.insert((
            action,
            Hoverable {
                base,
                hover: BUTTON_HOVER,
            },
        ));
    }
}

pub(crate) fn place_finder(
    panel: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
) {
    panel.spawn(bold(fonts, "Find a place", 18., PLAYER_COLOR));
    panel.spawn(text(
        fonts,
        "Choose a purpose, then locate a stop. Only explored places have known purposes.",
        12.,
        DIM,
    ));
    panel
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(5.),
            row_gap: Val::Px(5.),
            ..default()
        })
        .with_children(|filters| {
            for filter in PlaceFilter::ALL {
                chip(
                    filters,
                    fonts,
                    filter.label(),
                    Some(UiAction::FilterPlaces(filter)),
                    state.finder.filter == filter,
                );
            }
        });
    let entries = find_places(state, exploration, terrain);
    if entries.is_empty() {
        panel.spawn(text(
            fonts,
            format!(
                "No {} places explored yet. Move to reveal more of the city.",
                state.finder.filter.label().to_lowercase()
            ),
            13.,
            TEXT,
        ));
        return;
    }
    panel.spawn(text(
        fonts,
        "Signs: ⌂ Housing · U Study · € Work\nF Food · B Bars · T Transit · ? Unexplored",
        11.,
        DIM,
    ));
    let page_size = 3;
    let pages = entries.len().div_ceil(page_size);
    let page = state.finder.page.min(pages - 1);
    panel.spawn(text(
        fonts,
        if matches!(state.game.phase, Phase::Move { .. }) {
            "Reachable first · distance in movement points"
        } else {
            "Nearest by movement points · roll to travel"
        },
        11.,
        DIM,
    ));
    for entry in entries.iter().skip(page * page_size).take(page_size) {
        let name: String = entry.label.chars().take(33).collect();
        let name = if entry.label.chars().count() > 33 {
            format!("{name}…")
        } else {
            name
        };
        let distance = if entry.stops == 0 {
            "You are here".into()
        } else {
            format!(
                "{} point{}{}",
                entry.stops,
                if entry.stops == 1 { "" } else { "s" },
                if entry.reachable { " · reachable" } else { "" }
            )
        };
        let base = if entry.reachable {
            Color::srgb(0.08, 0.22, 0.25)
        } else {
            BUTTON
        };
        panel
            .spawn((
                UiAction::Locate(entry.id.clone()),
                Hoverable {
                    base,
                    hover: BUTTON_HOVER,
                },
                Node {
                    padding: UiRect::axes(Val::Px(8.), Val::Px(5.)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.),
                    border_radius: BorderRadius::all(Val::Px(5.)),
                    ..default()
                },
                BackgroundColor(base),
            ))
            .with_children(|row| {
                row.spawn(text(
                    fonts,
                    format!("{}{}", if entry.threat { "▲ " } else { "" }, name),
                    12.,
                    if entry.threat {
                        BAD
                    } else if entry.known {
                        TEXT
                    } else {
                        DIM
                    },
                ));
                row.spawn(text(
                    fonts,
                    distance,
                    11.,
                    if entry.reachable { PLAYER_COLOR } else { DIM },
                ));
            });
    }
    panel
        .spawn(Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.),
            ..default()
        })
        .with_children(|footer| {
            chip(
                footer,
                fonts,
                "‹",
                (page > 0).then(|| UiAction::PlacePage(page - 1)),
                false,
            );
            footer.spawn(text(
                fonts,
                format!("{} / {} · {} stops", page + 1, pages, entries.len()),
                11.,
                DIM,
            ));
            chip(
                footer,
                fonts,
                "›",
                (page + 1 < pages).then(|| UiAction::PlacePage(page + 1)),
                false,
            );
        });
}

#[derive(Component)]
pub(crate) struct ScrollablePanel;

/// Give clipped inspection and run-dialog panels their own scrolling. Walking ancestors lets labels and buttons scroll it too.
pub(crate) fn scroll_panels(
    mut wheel: MessageReader<MouseWheel>,
    hover: Res<HoverMap>,
    parents: Query<&ChildOf>,
    mut panels: Query<(&ComputedNode, &mut ScrollPosition), With<ScrollablePanel>>,
) {
    let delta = wheel
        .read()
        .map(|event| {
            event.y
                * if event.unit == MouseScrollUnit::Line {
                    28.
                } else {
                    1.
                }
        })
        .sum::<f32>();
    if delta == 0. {
        return;
    }
    let target = hover.get(&PointerId::Mouse).and_then(|hits| {
        hits.keys().find_map(|entity| {
            let mut entity = *entity;
            for _ in 0..16 {
                if panels.get(entity).is_ok() {
                    return Some(entity);
                }
                entity = parents.get(entity).ok()?.parent();
            }
            None
        })
    });
    if let Some(target) = target
        && let Ok((node, mut scroll)) = panels.get_mut(target)
    {
        let limit = ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.);
        scroll.0.y = (scroll.0.y - delta).clamp(0., limit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (UiState, Exploration, TerrainCache) {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data.clone(), 1867);
        game.phase = Phase::Move { steps: 3 };
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for n in &game.map().nodes {
            lo = lo.min(world(n.pos));
            hi = hi.max(world(n.pos));
        }
        let mut exploration = Exploration::default();
        exploration.reveal(
            game.seed,
            "city".into(),
            MapBounds {
                min: lo - Vec2::splat(450.),
                max: hi + Vec2::splat(450.),
            },
            world(game.map().node(&game.position).unwrap().pos),
        );
        (
            UiState {
                game,
                data,
                inspected: None,
                finder: PlaceFinder::default(),
                dirty: true,
                map_dirty: true,
                log: VecDeque::new(),
                selected: vec![],
                picked: None,
                last_size: Vec2::ZERO,
                recenter: false,
                turn_marker: (0, 0),
            },
            exploration,
            TerrainCache::default(),
        )
    }
    fn explore_all(state: &UiState, exploration: &mut Exploration) {
        let bounds = exploration.bounds().unwrap();
        for node in &state.game.map().nodes {
            exploration.reveal(state.game.seed, "city".into(), bounds, world(node.pos));
        }
        exploration.reveal(
            state.game.seed,
            "city".into(),
            bounds,
            world(state.game.map().node(&state.game.position).unwrap().pos),
        );
    }
    #[test]
    fn categories_only_contain_explored_places_of_the_requested_purpose() {
        let (mut state, mut exploration, terrain) = setup();
        explore_all(&state, &mut exploration);
        for filter in PlaceFilter::ALL {
            state.finder.filter = filter;
            let entries = find_places(&state, &exploration, &terrain);
            assert!(!entries.is_empty(), "expected real places for {filter:?}");
            for entry in entries {
                assert!(entry.known);
                assert!(filter.matches(&state.game.map().node(&entry.id).unwrap().kind));
            }
        }
    }
    #[test]
    fn unknown_reachable_stops_do_not_reveal_names_categories_or_threats() {
        let (mut state, exploration, terrain) = setup();
        state.game.phase = Phase::Move { steps: 1000 };
        let entries = find_places(&state, &exploration, &terrain);
        let hidden: Vec<_> = entries.iter().filter(|e| !e.known).collect();
        assert!(!hidden.is_empty());
        assert!(
            hidden
                .iter()
                .all(|e| e.label == "[?] Unexplored stop" && !e.threat)
        );
        state.finder.filter = PlaceFilter::Study;
        assert!(
            find_places(&state, &exploration, &terrain)
                .iter()
                .all(|entry| entry.known
                    && state.game.map().node(&entry.id).unwrap().kind == "university")
        );
    }
    #[test]
    fn reachability_and_sorting_follow_game_stop_distances() {
        let (state, mut exploration, terrain) = setup();
        explore_all(&state, &mut exploration);
        let entries = find_places(&state, &exploration, &terrain);
        let distances = state.game.map().distances(&state.game.position);
        assert!(entries.iter().any(|e| e.reachable));
        assert!(entries.iter().any(|e| !e.reachable));
        for entry in &entries {
            assert_eq!(entry.stops, distances[&entry.id]);
            assert_eq!(entry.reachable, entry.stops <= 3);
        }
        assert!(
            entries
                .windows(2)
                .all(|pair| (!pair[0].reachable, pair[0].stops)
                    <= (!pair[1].reachable, pair[1].stops))
        );
    }
    #[test]
    fn remembered_threats_stay_hidden_in_finder_rows() {
        let (mut state, mut exploration, terrain) = setup();
        explore_all(&state, &mut exploration);
        state.game.node_enemies.clear();
        state.game.police.clear();
        let here = world(state.game.map().node(&state.game.position).unwrap().pos);
        let far = state
            .game
            .map()
            .nodes
            .iter()
            .find(|n| n.kind != "street" && world(n.pos).distance(here) > SIGHT * 3.)
            .unwrap()
            .clone();
        state
            .game
            .node_enemies
            .insert(far.id.clone(), "aggressive_drunk".into());
        let entries = find_places(&state, &exploration, &terrain);
        assert!(!entries.iter().find(|e| e.id == far.id).unwrap().threat);
        exploration.reveal(
            state.game.seed,
            "city".into(),
            exploration.bounds().unwrap(),
            world(far.pos),
        );
        assert!(
            find_places(&state, &exploration, &terrain)
                .iter()
                .find(|e| e.id == far.id)
                .unwrap()
                .threat
        );
    }
    #[test]
    fn locating_and_filtering_do_not_move_the_player_or_reveal_the_city() {
        let (mut state, exploration, _) = setup();
        let origin = state.game.position.clone();
        let round = state.game.round;
        let charted = exploration.fraction();
        let target = state
            .game
            .map()
            .nodes
            .iter()
            .find(|n| n.id != origin)
            .unwrap()
            .id
            .clone();
        state.dispatch(UiAction::Locate(target.clone()));
        assert_eq!(state.inspected.as_ref(), Some(&target));
        assert_eq!(state.finder.focus.as_ref(), Some(&target));
        assert_eq!(state.game.position, origin);
        assert_eq!(state.game.round, round);
        assert_eq!(exploration.fraction(), charted);
        state.dispatch(UiAction::PlacePage(3));
        state.dispatch(UiAction::FilterPlaces(PlaceFilter::Housing));
        assert_eq!(state.finder.page, 0);
        assert_eq!(state.finder.filter, PlaceFilter::Housing);
        assert!(state.inspected.is_none());
        assert_eq!(state.game.position, origin);
        assert!(matches!(state.game.phase, Phase::Move { steps: 3 }));
        state.dispatch(UiAction::NewGame);
        assert_eq!(state.finder.filter, PlaceFilter::All);
        assert!(state.finder.focus.is_none());
    }
}
