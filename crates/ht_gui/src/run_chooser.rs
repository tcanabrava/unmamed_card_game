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
    fn id(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Easy => "Easy · 50 buildings",
            Self::Normal => "Normal · 100 buildings",
            Self::Hard => "Hard · 150 buildings",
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
#[derive(Resource)]
pub(crate) struct RunChooser {
    pub open: bool,
    pub consume_keys: bool,
    selected: RunDifficulty,
    nationality: ht_core::game::Nationality,
    pub(crate) progress: CampaignProgress,
    current: RunDifficulty,
    city: Option<String>,
    error: Option<String>,
    data_dir: PathBuf,
    building_maps: bool,
}
#[derive(Component, Clone, Copy)]
pub(crate) enum RunAction {
    Select(RunDifficulty),
    Nationality(ht_core::game::Nationality),
    Cancel,
    Start,
    Save,
    Resume,
}
#[derive(Component)]
pub(crate) struct RunChooserRoot;
impl RunChooser {
    pub fn new(state: &UiState, data_dir: PathBuf) -> Self {
        Self {
            open: false,
            nationality: state
                .game
                .nationality
                .unwrap_or(ht_core::game::Nationality::Avelune),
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
        self.progress.retry();
        self.nationality = state
            .game
            .nationality
            .filter(|n| self.progress.available(*n))
            .unwrap_or(ht_core::game::Nationality::Avelune);
        self.selected = RunDifficulty::current(state);
        self.current = self.selected;
        self.city = state.game.map().city.clone();
        self.error = None;
    }
    fn available(&self, difficulty: RunDifficulty) -> bool {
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
    fn replacement(&self, state: &UiState) -> Result<Arc<GameData>, String> {
        if !self.building_maps || self.selected == RunDifficulty::current(state) {
            return Ok(state.data.clone());
        }
        if !self.available(self.selected) {
            return Err("This difficulty is not included in this data set.".into());
        }
        let data =
            GameData::load_difficulty(&self.data_dir, self.selected.id()).map_err(|errors| {
                format!(
                    "Could not load this map. {}",
                    errors
                        .first()
                        .map(String::as_str)
                        .unwrap_or("Invalid map data.")
                )
            })?;
        for map in &data.maps {
            if map
                .navigation
                .as_ref()
                .is_none_or(|nav| nav.difficulty != self.selected.id())
            {
                return Err("This data set does not contain the selected difficulty.".into());
            }
            if city_bytes(ht_terrain::baked::map_fingerprint(map)).is_none() {
                return Err("This map is not included in this build. Rebuild the game with this data set before starting it.".into());
            }
        }
        Ok(Arc::new(data))
    }
    pub(crate) fn show_error(&mut self, error: String) {
        self.open = true;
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
            RunAction::Save | RunAction::Resume => {}
            RunAction::Cancel => {
                self.open = false;
                self.error = None;
            }
            RunAction::Nationality(n) => {
                if self.progress.available(n) {
                    self.nationality = n;
                    self.error = None;
                }
            }
            RunAction::Select(difficulty) => {
                if self.available(difficulty) {
                    self.selected = difficulty;
                    self.error = None;
                }
            }
            RunAction::Start => match self.replacement(state).and_then(|data| {
                if !self.progress.available(self.nationality) {
                    return Err("Finish the previous nationality to unlock this run.".into());
                }
                Game::new_campaign(data, seed, self.nationality)
            }) {
                Ok(game) => {
                    state.replace_run(game);
                    exploration.reset_run();
                    self.open = false;
                    self.error = None;
                    return true;
                }
                Err(error) => self.error = Some(error),
            },
        }
        false
    }
}
pub(crate) fn run_active(
    chooser: Res<RunChooser>,
    presentation: Option<Res<Presentation>>,
    state: Res<UiState>,
) -> bool {
    !chooser.open && !story_active(&state.game) && !presentation.is_some_and(|p| p.busy())
}
pub(crate) fn run_button(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: &str,
    action: Option<RunAction>,
    selected: bool,
) {
    let color = if selected {
        Color::srgb(0.05, 0.32, 0.35)
    } else {
        BUTTON
    };
    let mut entity = parent.spawn((
        Node {
            padding: UiRect::all(Val::Px(12.)),
            border_radius: BorderRadius::all(Val::Px(6.)),
            ..default()
        },
        BackgroundColor(color),
    ));
    entity.with_child(text(
        fonts,
        label,
        15.,
        if action.is_some() { TEXT } else { DIM },
    ));
    if let Some(action) = action {
        entity.insert((
            action,
            Hoverable {
                base: color,
                hover: BUTTON_HOVER,
            },
        ));
    }
}
pub(crate) fn render_run_chooser(
    mut commands: Commands,
    chooser: Res<RunChooser>,
    state: Res<UiState>,
    session: Res<SaveSession>,
    fonts: Option<Res<Fonts>>,
    roots: Query<Entity, With<RunChooserRoot>>,
) {
    if !chooser.is_changed() && (!chooser.open || !roots.is_empty()) {
        return;
    }
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    if !chooser.open {
        return;
    }
    let Some(fonts) = fonts else {
        return;
    };
    commands.spawn((RunChooserRoot,MapUiBlocker,GlobalZIndex(1000),Node{position_type:PositionType::Absolute,width:Val::Percent(100.),height:Val::Percent(100.),align_items:AlignItems::Center,justify_content:JustifyContent::Center,..default()},BackgroundColor(Color::srgba(0.,0.,0.,0.8))))
        .with_children(|root|{root.spawn((ScrollablePanel,ScrollPosition::default(),Node{width:Val::Percent(88.),max_width:Val::Px(680.),max_height:Val::Percent(94.),padding:UiRect::all(Val::Px(24.)),row_gap:Val::Px(12.),flex_direction:FlexDirection::Column,overflow:Overflow::scroll_y(),border_radius:BorderRadius::all(Val::Px(12.)),..default()},BackgroundColor(PANEL)))
        .with_children(|outer|{outer.spawn(Node{flex_direction:FlexDirection::Column,row_gap:Val::Px(12.),flex_shrink:0.,..default()}).with_children(|panel|{
            panel.spawn(bold(&fonts,"A place to begin",24.,TEXT));
            panel.spawn(text(&fonts,"Four fictional nationalities. One university. Different access to support. Graduate to unlock the next perspective.",14.,TEXT));
            for n in ht_core::game::Nationality::ALL {
                let profile=n.profile();
                let available=chooser.progress.available(n);
                let label=format!("{}{}. {}{}\n{}",if chooser.nationality==n {"● "}else{""},n.index()+1,profile.country,if available {""}else{" · locked"},if available {profile.summary(state.data.difficulty_presets.get(chooser.selected.id()).map_or(state.data.config.start_money,|p|p.start_money))}else{format!("Graduate as {} to unlock",ht_core::game::Nationality::ALL[n.index()-1].profile().nationality)});
                run_button(panel,&fonts,&label,available.then_some(RunAction::Nationality(n)),chooser.nationality==n);
            }
            panel.spawn(text(&fonts,chooser.nationality.profile().description.clone(),13.,TEXT));
            if let Some(error)=&chooser.progress.error {panel.spawn(text(&fonts,error,13.,BAD));}
            panel.spawn(text(&fonts,"Starting or resuming replaces this run. Cancel keeps your current game. New runs clear exploration; saves retain it.",14.,DIM));
            if session.has_save() {run_button(panel,&fonts,&session.resume_label(),Some(RunAction::Resume),false);}else{panel.spawn(text(&fonts,"No saved run yet. Use Save [F5] during play.",12.,DIM));}
            if chooser.building_maps {
                panel.spawn(bold(&fonts,"City size / map difficulty",15.,TEXT));
                panel.spawn(Node {column_gap:Val::Px(6.), flex_wrap:FlexWrap::Wrap,..default()}).with_children(|row| {
                    for difficulty in [RunDifficulty::Easy,RunDifficulty::Normal,RunDifficulty::Hard] {
                        run_button(row,&fonts,difficulty.label(),chooser.available(difficulty).then_some(RunAction::Select(difficulty)),chooser.selected==difficulty);
                    }
                });
                if let Some(preset)=state.data.difficulty_presets.get(chooser.selected.id()) {
                    panel.spawn(text(&fonts,format!("{} · {}",chooser.nationality.profile().summary(preset.start_money),preset.support_summary(state.data.config.rent_interval)),13.,TEXT));
                }
                panel.spawn(text(&fonts,"Nationality changes your initial grant and support cards. Map difficulty sets city size and baseline resources. Grades and social do not change with nationality.",12.,DIM));
            }else{panel.spawn(text(&fonts,"Restart the current custom map.",15.,TEXT));}
            if let Some(error)=&chooser.error {panel.spawn(text(&fonts,error,13.,BAD));}
            run_button(panel,&fonts,"Start new run",Some(RunAction::Start),false);
            run_button(panel,&fonts,"Cancel [Escape]",Some(RunAction::Cancel),false);
        });});});
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (UiState, RunChooser, Exploration) {
        let data_dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let data = Arc::new(GameData::load(&data_dir).unwrap());
        let game = Game::new(data.clone(), 1867);
        let state = UiState {
            game,
            data,
            inspected: Some("place_paris".into()),
            finder: PlaceFinder {
                filter: PlaceFilter::Housing,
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
        };
        let chooser = RunChooser::new(&state, data_dir);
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
        assert!(!chooser.open);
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
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(!app.world().resource::<RunChooser>().open);
        assert!(matches!(
            app.world().resource::<UiState>().game.phase,
            Phase::Bus
        ));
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
