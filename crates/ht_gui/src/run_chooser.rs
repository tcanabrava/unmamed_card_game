//! A reversible new-run dialog. Validate the replacement before discarding a run.
use crate::prelude::*;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunDifficulty {
    Easy,
    Normal,
    Hard,
}
impl RunDifficulty {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }
    pub(crate) fn label(self) -> UiText {
        match self {
            Self::Easy => msg("difficulty-easy"),
            Self::Normal => msg("difficulty-normal"),
            Self::Hard => msg("difficulty-hard"),
        }
    }
    fn current(state: &UiState) -> Self {
        match state
            .game
            .map()
            .navigation
            .as_ref()
            .map(|n| n.difficulty.as_str())
        {
            Some("easy") => Self::Easy,
            Some("hard") => Self::Hard,
            _ => Self::Normal,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuPage {
    Home,
    /// Who the student is, before where they come from.
    Student,
    NewGame,
    Credits,
    Resume,
}
#[derive(Resource)]
pub(crate) struct RunChooser {
    pub open: bool,
    pub(crate) page: MenuPage,
    pub(crate) difficulty_open: bool,
    pub(crate) quit: bool,
    pub(crate) has_run: bool,
    pub consume_keys: bool,
    pub(crate) selected: RunDifficulty,
    pub(crate) deck_style: DeckStyle,
    pub(crate) nationality: ht_core::game::Nationality,
    pub(crate) look: ht_core::game::Look,
    pub(crate) progress: CampaignProgress,
    current: RunDifficulty,
    city: Option<String>,
    pub(crate) error: Option<UiText>,
    data_dir: PathBuf,
    pub(crate) building_maps: bool,
}
#[derive(Component, Clone, Copy)]
pub(crate) enum RunAction {
    Select(RunDifficulty),
    NewGame,
    /// From the student to their country.
    ChooseCountry,
    Credits,
    Quit,
    ToggleDifficulty,
    Nationality(ht_core::game::Nationality),
    Deck(DeckStyle),
    Cancel,
    Start,
    Save,
    Resume,
    History,
}
#[derive(Component)]
pub(crate) struct RunChooserRoot;
impl RunChooser {
    pub fn new(state: &UiState, data_dir: PathBuf) -> Self {
        Self {
            open: false,
            page: MenuPage::Home,
            difficulty_open: false,
            quit: false,
            has_run: false,
            deck_style: state.game.deck_style,
            nationality: state
                .game
                .nationality
                .unwrap_or(ht_core::game::Nationality::Avelune),
            look: state.game.look.clone(),
            progress: CampaignProgress::default(),
            consume_keys: false,
            selected: RunDifficulty::current(state),
            current: RunDifficulty::current(state),
            city: state.game.map().city.clone(),
            error: None,
            data_dir,
            building_maps: state.game.map().navigation.is_some(),
        }
    }
    pub fn show(&mut self, state: &UiState) {
        self.open = true;
        self.page = MenuPage::NewGame;
        self.difficulty_open = false;
        self.progress.retry();
        self.deck_style = state.game.deck_style;
        self.look = state.game.look.clone();
        self.nationality = state
            .game
            .nationality
            .filter(|n| self.progress.available(*n))
            .unwrap_or(ht_core::game::Nationality::Avelune);
        self.selected = if self.progress.completed > 0 {
            RunDifficulty::current(state)
        } else {
            RunDifficulty::Normal
        };
        self.current = RunDifficulty::current(state);
        self.city = state.game.map().city.clone();
        self.error = None;
    }
    pub(crate) fn show_home(&mut self, state: &UiState) {
        self.show(state);
        self.page = MenuPage::Home;
    }
    pub(crate) fn show_resume(&mut self, state: &UiState) {
        self.show(state);
        self.page = MenuPage::Resume;
    }
    pub(crate) fn back(&mut self) {
        if self.difficulty_open {
            self.difficulty_open = false;
        } else if self.page == MenuPage::NewGame {
            self.page = MenuPage::Student;
            self.error = None;
        } else if self.page != MenuPage::Home {
            self.page = MenuPage::Home;
            self.error = None;
        } else if self.has_run {
            self.open = false;
        }
    }
    pub(crate) fn available(&self, difficulty: RunDifficulty) -> bool {
        if !self.building_maps {
            return difficulty == RunDifficulty::Normal;
        }
        difficulty == self.current
            || (self.city.is_some()
                && (difficulty == RunDifficulty::Normal
                    || self
                        .data_dir
                        .join(format!(
                            "cities/{}-{}.json",
                            self.city.as_deref().unwrap(),
                            difficulty.id()
                        ))
                        .is_file()))
    }
    fn replacement(&self, state: &UiState) -> Result<Arc<GameData>, UiText> {
        if !self.building_maps || self.selected == RunDifficulty::current(state) {
            return Ok(state.data.clone());
        }
        if !self.available(self.selected) {
            return Err(msg("ui-this-difficulty-is-not-included-in-this-data-set"));
        }
        let data =
            GameData::load_difficulty(&self.data_dir, self.selected.id()).map_err(|errors| {
                msg("core-ui-run_chooser-could-not-load-this-map").arg(
                    "v0",
                    errors
                        .first()
                        .map(UiText::from)
                        .unwrap_or_else(|| msg("ui-invalid-map-data")),
                )
            })?;
        for map in &data.maps {
            if map
                .navigation
                .as_ref()
                .is_none_or(|nav| nav.difficulty != self.selected.id())
            {
                return Err(msg(
                    "ui-this-data-set-does-not-contain-the-selected-difficulty",
                ));
            }
            if city_bytes(ht_terrain::baked::map_fingerprint(map)).is_none() {
                return Err(msg(
                    "ui-this-map-is-not-included-in-this-build-rebuild-the-game-with-this-data-set-before-starting",
                ));
            }
        }
        Ok(Arc::new(data))
    }
    pub(crate) fn show_error(&mut self, error: UiText) {
        self.open = true;
        self.page = MenuPage::Resume;
        self.error = Some(error);
    }
    pub fn apply(
        &mut self,
        action: RunAction,
        state: &mut UiState,
        exploration: &mut Exploration,
        seed: u64,
    ) -> bool {
        if !self.open {
            return false;
        }
        match action {
            RunAction::Save | RunAction::Resume | RunAction::History => {}
            RunAction::NewGame => {
                self.show(state);
                self.page = MenuPage::Student;
            }
            RunAction::ChooseCountry => self.page = MenuPage::NewGame,
            RunAction::Credits => self.page = MenuPage::Credits,
            RunAction::Quit => self.quit = true,
            RunAction::ToggleDifficulty => {
                if self.progress.completed > 0 {
                    self.difficulty_open = !self.difficulty_open;
                }
            }
            RunAction::Cancel => self.back(),
            RunAction::Deck(style) => {
                self.deck_style = style;
                self.error = None;
            }
            RunAction::Nationality(n) => {
                self.nationality = n;
                self.error = None;
            }
            RunAction::Select(difficulty) => {
                if self.progress.completed > 0 && self.available(difficulty) {
                    self.selected = difficulty;
                    self.difficulty_open = false;
                    self.error = None;
                }
            }
            RunAction::Start => match self.replacement(state).and_then(|data| {
                if !self.progress.available(self.nationality) {
                    return Err(msg("ui-finish-the-previous-nationality-to-unlock-this-run"));
                }
                Game::new_with_deck(data, seed, Some(self.nationality), self.deck_style)
                    .map_err(UiText::from)
            }) {
                Ok(mut game) => {
                    game.look = self.look.clone();
                    state.replace_run(game);
                    exploration.reset_run();
                    self.open = false;
                    self.has_run = true;
                    self.error = None;
                    return true;
                }
                Err(error) => self.error = Some(error),
            },
        }
        false
    }
}
pub(crate) fn run_button(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: impl Into<UiText>,
    action: Option<RunAction>,
    selected: bool,
) {
    let color = if selected {
        TAB
    } else {
        PAPER_BUTTON
    };
    let mut entity = parent.spawn((
        Node {
            padding: UiRect::axes(Val::Px(14.), Val::Px(10.)),
            border: UiRect::all(Val::Px(2.)),
            border_radius: BorderRadius::all(Val::Px(6.)),
            ..default()
        },
        BackgroundColor(if action.is_some() { color } else { CARD_FACE }),
        BorderColor::all(if action.is_some() { INK } else { PAPER_BUTTON }),
    ));
    entity.with_child(text(
        fonts,
        label,
        15.,
        if selected { Color::WHITE } else if action.is_some() { INK } else { PENCIL },
    ));
    if let Some(action) = action {
        entity.insert((
            action,
            Hoverable {
                base: color,
                hover: if selected { TAB } else { PAPER_HOVER },
            },
        ));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn setup() -> (UiState, RunChooser, Exploration) {
        let data_dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let data = Arc::new(GameData::load(&data_dir).unwrap());
        let game = Game::new(data.clone(), 1867);
        let state = UiState {
            game,
            data,
            inspected: Some("place_paris".into()),
            finder: PlaceFinder {
                filter: PlaceFilter::Housing,
                extra_filters: default(),
                page: 2,
                focus: Some("place_paris".into()),
            },
            dirty: false,
            map_dirty: false,
            log: VecDeque::from(["old run".into()]),
            selected: vec![0],
            picked: Some(0),
            last_size: Vec2::ZERO,
            recenter: false,
            turn_marker: (5, 1),
            skip_opening: false,
        };
        let mut chooser = RunChooser::new(&state, data_dir);
        chooser.progress.completed = 1;
        chooser.has_run = true;
        let mut exploration = Exploration::default();
        exploration.reveal(
            1867,
            "city".into(),
            MapBounds {
                min: Vec2::splat(-8000.),
                max: Vec2::splat(8000.),
            },
            Vec2::ZERO,
        );
        (state, chooser, exploration)
    }
    #[test]
    fn only_a_new_run_gets_the_selected_deck() {
        let (mut state, mut chooser, mut exploration) = setup();
        chooser.show(&state);
        chooser.apply(
            RunAction::Deck(DeckStyle::Union),
            &mut state,
            &mut exploration,
            7,
        );
        assert_eq!(state.game.deck_style, DeckStyle::Mixed);
        chooser.look.hair_color = "blue".into();
        assert!(chooser.apply(RunAction::Start, &mut state, &mut exploration, 7));
        assert_eq!(state.game.look.hair_color, "blue");
        assert_eq!(state.game.deck_style, DeckStyle::Union);
        assert!(
            state
                .game
                .hand
                .iter()
                .chain(&state.game.deck.draw)
                .any(|id| id == "renters_meeting")
        );
        chooser.show(&state);
        assert_eq!(chooser.deck_style, DeckStyle::Union);
    }

    #[test]
    fn cancelling_keeps_the_run_and_exploration() {
        let (mut state, mut chooser, mut exploration) = setup();
        let before = (
            state.game.seed,
            state.game.position.clone(),
            exploration.revision,
            state.inspected.clone(),
            state.picked,
        );
        chooser.show(&state);
        chooser.apply(
            RunAction::Select(RunDifficulty::Hard),
            &mut state,
            &mut exploration,
            7,
        );
        assert_eq!(state.game.map().nodes.len(), 100);
        chooser.apply(RunAction::Cancel, &mut state, &mut exploration, 7);
        assert!(chooser.open && chooser.page == MenuPage::Student);
        chooser.apply(RunAction::Cancel, &mut state, &mut exploration, 7);
        assert!(chooser.open && chooser.page == MenuPage::Home);
        assert_eq!(
            before,
            (
                state.game.seed,
                state.game.position.clone(),
                exploration.revision,
                state.inspected.clone(),
                state.picked
            )
        );
    }
    #[test]
    fn switching_difficulty_resets_run_state_and_fog_with_a_new_data_identity() {
        let (mut state, mut chooser, mut exploration) = setup();
        let old = state.data.clone();
        let revision = exploration.revision;
        chooser.show(&state);
        chooser.apply(
            RunAction::Select(RunDifficulty::Hard),
            &mut state,
            &mut exploration,
            7,
        );
        assert!(chooser.apply(RunAction::Start, &mut state, &mut exploration, 7));
        assert_eq!(state.game.map().nodes.len(), 150);
        assert_eq!(state.game.seed, 7);
        assert!(Arc::ptr_eq(&state.data, &state.game.data));
        assert!(!Arc::ptr_eq(&old, &state.data));
        assert!(state.inspected.is_none());
        assert!(state.picked.is_none());
        assert!(state.selected.is_empty());
        assert_eq!(state.finder.filter, PlaceFilter::All);
        assert_eq!(state.finder.page, 0);
        assert!(state.finder.focus.is_none());
        assert!(state.recenter && state.dirty && state.map_dirty);
        assert!(!state.log.iter().any(|l| l == "old run"));
        assert!(exploration.revision > revision);
        assert_eq!(exploration.fraction(), 0.);
        assert!(exploration.player.is_none());
    }
    #[test]
    fn unavailable_replacements_keep_the_current_run() {
        let (mut state, mut chooser, mut exploration) = setup();
        let old = state.data.clone();
        let revision = exploration.revision;
        chooser.show(&state);
        chooser.selected = RunDifficulty::Hard;
        chooser.data_dir = PathBuf::from("/missing/hostile-takeover-data");
        assert!(!chooser.apply(RunAction::Start, &mut state, &mut exploration, 7));
        assert!(chooser.open && chooser.error.is_some());
        assert!(Arc::ptr_eq(&old, &state.data));
        assert_eq!(state.game.seed, 1867);
        assert_eq!(exploration.revision, revision);
    }
    #[test]
    fn same_difficulty_restart_works_from_the_loaded_custom_data() {
        let (mut state, mut chooser, mut exploration) = setup();
        let old = state.data.clone();
        chooser.data_dir = PathBuf::from("/missing/custom-data");
        chooser.show(&state);
        assert!(chooser.apply(RunAction::Start, &mut state, &mut exploration, 7));
        assert!(Arc::ptr_eq(&old, &state.data));
        assert_eq!(state.game.seed, 7);
    }
    #[test]
    fn travel_allows_wheel_and_keyboard_zoom_without_accepting_gameplay_or_map_clicks() {
        let (mut state, chooser, exploration) = setup();
        state.game.roll_bus().unwrap();
        state.game.travel("rue_strasbourg").unwrap();
        assert!(matches!(&state.game.phase,Phase::Encounter(enc) if !enc.opening_locked));
        let mut motion = TravelMotion::default();
        motion.start(vec![Vec3::ZERO, Vec3::X * 100.]);
        let target = Vec2::new(10., 20.);
        let mut app = App::new();
        app.insert_resource(state)
            .insert_resource(chooser)
            .insert_resource(exploration)
            .insert_resource(motion)
            .insert_resource(CameraControl {
                target: Some(target),
                ..default()
            })
            .init_resource::<MapPointer>()
            .init_resource::<HoverMap>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<SaveSession>()
            .add_message::<MouseWheel>()
            .add_systems(
                Update,
                (
                    handle_keys,
                    describe_map_pointer,
                    ht_map_view::handle_map_pointer,
                )
                    .chain(),
            );
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(100., 100.)));
        let window = app.world_mut().spawn(window).id();
        app.world_mut()
            .spawn((CityCamera, Camera::default(), GlobalTransform::default()));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyCode::Equal);
            keys.press(KeyCode::Space);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<CameraControl>().zoom, 0.8);
        assert!(
            matches!(&app.world().resource::<UiState>().game.phase,Phase::Encounter(enc) if !enc.opening_locked)
        );
        assert!(app.world().resource::<MapPointer>().enabled);
        assert!(app.world().resource::<MapPointer>().zoom_only);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        let scroll = MouseWheel {
            unit: bevy::input::mouse::MouseScrollUnit::Line,
            x: 0.,
            y: 1.,
            window,
            phase: bevy::input::touch::TouchPhase::Moved,
        };
        app.world_mut().write_message(scroll.clone());
        app.update();
        assert!(app.world().resource::<CameraControl>().zoom_target.unwrap() < 0.8);
        assert!(app.world().resource::<MapPointer>().clicked.is_none());
        assert!(app.world().resource::<CameraControl>().press.is_none());
        assert_eq!(app.world().resource::<CameraControl>().target, Some(target));
        // Arrival ends the zoom exception: the battle now owns all input.
        app.world_mut()
            .resource_mut::<TravelMotion>()
            .place(Vec3::X * 100.);
        app.world_mut().resource_mut::<CameraControl>().zoom_target = None;
        app.world_mut().write_message(scroll);
        app.update();
        assert!(!app.world().resource::<MapPointer>().enabled);
        assert!(
            app.world()
                .resource::<CameraControl>()
                .zoom_target
                .is_none()
        );
    }
    #[test]
    fn modal_keyboard_shortcuts_cannot_advance_the_game() {
        let (state, mut chooser, exploration) = setup();
        chooser.show(&state);
        let mut app = App::new();
        app.insert_resource(state)
            .insert_resource(chooser)
            .insert_resource(exploration)
            .insert_resource(CameraControl::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<SaveSession>()
            .add_systems(Update, handle_keys);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert!(matches!(
            app.world().resource::<UiState>().game.phase,
            Phase::Bus
        ));
        // Back through the pages, one at a time.
        for page in [MenuPage::Student, MenuPage::Home] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(KeyCode::Escape);
            app.update();
            assert_eq!(app.world().resource::<RunChooser>().page, page);
        }
        assert!(matches!(
            app.world().resource::<UiState>().game.phase,
            Phase::Bus
        ));
    }
    #[test]
    fn enter_travels_to_the_chosen_stop_only_when_it_is_in_reach() {
        let after_enter = |steps: u32, stop: fn(&Game) -> String| {
            let (mut state, mut chooser, exploration) = setup();
            chooser.open = false;
            state.game.story_page = 3;
            state.game.phase = Phase::Move { steps };
            let (from, to) = (state.game.position.clone(), stop(&state.game));
            state.inspected = Some(to.clone());
            let mut app = App::new();
            app.insert_resource(state)
                .insert_resource(chooser)
                .insert_resource(exploration)
                .insert_resource(CameraControl::default())
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<SaveSession>()
                .add_systems(Update, handle_keys);
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::Enter);
            app.update();
            let game = &app.world().resource::<UiState>().game;
            (from, to, game.position.clone(), matches!(game.phase, Phase::Move { .. }))
        };
        let near = |game: &Game| game.map().neighbours(&game.position)[0].to_string();
        let (_, to, now, _) = after_enter(6, near);
        assert_eq!(now, to);
        let far = |game: &Game| {
            let costs = game.travel_distances();
            costs.iter().max_by_key(|(_, cost)| **cost).unwrap().0.clone()
        };
        let (from, _, now, waiting) = after_enter(1, far);
        assert!(now == from && waiting);
        // Staying ends the movement, so it keeps its own button.
        let (_, _, _, waiting) = after_enter(6, |game| game.position.clone());
        assert!(waiting);
    }
    #[test]
    fn unbaked_replacement_is_rejected_before_discarding_the_run() {
        fn copy_data(from: &std::path::Path, to: &std::path::Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap() {
                let entry = entry.unwrap();
                let target = to.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    copy_data(&entry.path(), &target);
                } else {
                    std::fs::copy(entry.path(), target).unwrap();
                }
            }
        }
        let (mut state, mut chooser, mut exploration) = setup();
        let old = state.data.clone();
        let directory = std::env::temp_dir().join(format!("ht_unbaked_run_{}", std::process::id()));
        copy_data(&chooser.data_dir, &directory);
        let file = directory.join("cities/luxembourg-hard.json");
        let json = std::fs::read_to_string(&file).unwrap();
        let seed: u64 = json
            .split_once("\"seed\":")
            .unwrap()
            .1
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap();
        std::fs::write(
            &file,
            json.replacen(
                &format!("\"seed\":{seed}"),
                &format!("\"seed\":{}", seed + 1),
                1,
            ),
        )
        .unwrap();
        chooser.data_dir = directory.clone();
        chooser.show(&state);
        chooser.apply(
            RunAction::Select(RunDifficulty::Hard),
            &mut state,
            &mut exploration,
            7,
        );
        let started = chooser.apply(RunAction::Start, &mut state, &mut exploration, 7);
        std::fs::remove_dir_all(directory).unwrap();
        assert!(!started);
        assert!(
            chooser
                .error
                .as_ref()
                .unwrap()
                .contains("not included in this build")
        );
        assert!(Arc::ptr_eq(&old, &state.data));
        assert_eq!(state.game.seed, 1867);
        assert!(chooser.open);
    }
}

#[cfg(test)]
mod screen_tests {
    use super::*;
    fn labels(app: &mut App) -> Vec<String> {
        app.world_mut()
            .query::<&TranslatedText>()
            .iter(app.world())
            .map(|t| t.0.english())
            .collect()
    }
    #[test]
    fn menus_show_only_relevant_country_information_and_gate_the_dropdown() {
        let (state, mut chooser, _) = super::tests::setup();
        chooser.progress.completed = 0;
        chooser.show_home(&state);
        let mut app = App::new();
        app.insert_resource(chooser)
            .init_resource::<SaveSession>()
            .insert_resource(Fonts {
                regular: default(),
                bold: default(),
            })
            .add_systems(Update, render_run_chooser);
        app.update();
        assert_eq!(labels(&mut app), vec!["New Game", "Credits", "Quit"]);
        app.world_mut().resource_mut::<RunChooser>().show(&state);
        app.update();
        let text = labels(&mut app);
        assert!(text.iter().any(|t| t == "Start"));
        for style in DeckStyle::ALL {
            assert!(text.contains(&style.name().english()));
            assert_eq!(
                text.contains(&style.hint().english()),
                style == DeckStyle::Mixed
            );
        }
        assert!(text.iter().any(|t| t == "Back"));
        for n in ht_core::game::Nationality::ALL {
            assert!(text.contains(&n.profile().country));
            assert_eq!(
                text.contains(&n.profile().description),
                n == ht_core::game::Nationality::Avelune
            );
        }
        assert!(
            !text
                .iter()
                .any(|t| ["easy", "normal", "hard"].contains(&t.as_str()) || t.contains('▾'))
        );
        {
            let mut c = app.world_mut().resource_mut::<RunChooser>();
            c.progress.completed = 1;
            c.difficulty_open = true;
        }
        app.update();
        let text = labels(&mut app);
        for difficulty in ["easy", "normal", "hard"] {
            assert!(text.iter().any(|t| t == difficulty));
        }
    }
    #[test]
    fn back_and_credits_preserve_the_run_and_locked_countries_cannot_start() {
        let (mut state, mut chooser, mut exploration) = super::tests::setup();
        chooser.progress.completed = 0;
        chooser.has_run = false;
        chooser.show_home(&state);
        let original = (state.game.seed, exploration.revision);
        chooser.apply(RunAction::Credits, &mut state, &mut exploration, 7);
        assert_eq!(chooser.page, MenuPage::Credits);
        chooser.apply(RunAction::Cancel, &mut state, &mut exploration, 7);
        assert_eq!(chooser.page, MenuPage::Home);
        chooser.apply(RunAction::Cancel, &mut state, &mut exploration, 7);
        assert!(chooser.open); // Escape cannot reveal an unstarted map.
        chooser.apply(RunAction::NewGame, &mut state, &mut exploration, 7);
        chooser.apply(
            RunAction::Select(RunDifficulty::Hard),
            &mut state,
            &mut exploration,
            7,
        );
        assert_eq!(chooser.selected, RunDifficulty::Normal);
        chooser.apply(
            RunAction::Nationality(ht_core::game::Nationality::Dovaryn),
            &mut state,
            &mut exploration,
            7,
        );
        assert!(!chooser.apply(RunAction::Start, &mut state, &mut exploration, 7));
        assert_eq!(original, (state.game.seed, exploration.revision));
        chooser.apply(RunAction::Cancel, &mut state, &mut exploration, 7);
        chooser.has_run = true;
        chooser.apply(RunAction::Cancel, &mut state, &mut exploration, 7);
        assert!(!chooser.open);
    }
}
