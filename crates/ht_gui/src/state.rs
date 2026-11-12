//! UI state (the `Game` plus what the UI remembers) and how actions are dispatched.

use crate::prelude::*;

#[derive(Resource)]
pub(crate) struct UiState {
    pub(crate) game: Game,
    pub(crate) inspected: Option<String>,
    pub(crate) finder: PlaceFinder,
    pub(crate) data: Arc<GameData>,
    /// UI needs rebuilding.
    pub(crate) dirty: bool,
    /// Map entities need rebuilding.
    pub(crate) map_dirty: bool,
    pub(crate) log: VecDeque<UiText>,
    /// Hand indices of modifiers selected for the next encounter roll.
    pub(crate) selected: Vec<usize>,
    /// Hand index of the card lifted out of the fan (to read / play).
    pub(crate) picked: Option<usize>,
    pub(crate) last_size: Vec2,
    /// Move the camera to the student.
    pub(crate) recenter: bool,
    /// (round, map) of the last turn the camera centred on.
    pub(crate) turn_marker: (u32, usize),
}

#[derive(Resource)]
pub(crate) struct Fonts {
    pub(crate) regular: Handle<Font>,
    pub(crate) bold: Handle<Font>,
}

#[derive(Component)]
pub(crate) struct UiRoot;

#[derive(Component)]
pub(crate) struct MapRoot;

#[derive(Component)]
pub(crate) struct Tooltip;

#[derive(Component, Clone, Debug)]
pub(crate) enum UiAction {
    StoryNext,
    StoryBack,
    ReplayStory,
    RollBus,
    SetTravelMode(ht_core::data::TravelMode),
    Inspect(String),
    Locate(String),
    FilterPlaces(PlaceFilter),
    PlacePage(usize),
    CloseInspection,
    FindPlayer,
    Hand(usize),
    PlayPicked,
    NodeOption(usize),
    Travel(String),
    Pass,
    Flee,
    Draft(usize),
    Answer(usize),
    NewGame,
}

/// Background colours for clickable things.
#[derive(Component)]
pub(crate) struct Hoverable {
    pub(crate) base: Color,
    pub(crate) hover: Color,
}

/// A card in the fan: how it sits idle, and how it looks when hovered.
#[derive(Component)]
pub(crate) struct FanCard {
    pub(crate) rest: UiTransform,
    pub(crate) hover: UiTransform,
    pub(crate) z: i32,
    pub(crate) hovered: bool,
}

/// Map (JSON, y down) → world (y up).
pub(crate) fn world(pos: [f32; 2]) -> Vec2 {
    Vec2::new(pos[0], -pos[1])
}

impl UiState {
    pub(crate) fn pull_log(&mut self) {
        for line in self.game.drain_messages() {
            match line {
                UiText::Raw(raw)=>for l in raw.lines(){self.log.push_back(l.into());},
                other=>self.log.push_back(other),
            }
        }
        while self.log.len() > LOG_KEEP {
            self.log.pop_front();
        }
    }

    pub(crate) fn notice(&mut self, message: impl Into<UiText>) {
        self.log.push_back(message.into());
        while self.log.len() > LOG_KEEP {
            self.log.pop_front();
        }
        self.dirty = true;
    }
    pub(crate) fn touch(&mut self) {
        self.dirty = true;
        self.map_dirty = true;
    }

    pub(crate) fn dispatch(&mut self, action: UiAction) {
        if story_active(&self.game) && !matches!(action, UiAction::StoryNext | UiAction::StoryBack)
        {
            return;
        }
        let presentation_only = matches!(
            action,
            UiAction::FindPlayer
                | UiAction::StoryNext
                | UiAction::StoryBack
                | UiAction::ReplayStory
        ) || matches!(action,UiAction::Hand(i) if self.picked!=Some(i) || matches!(self.game.phase,Phase::Encounter(_)) && self.game.hand.get(i).is_some_and(|id|self.data.cards[id].kind==CardKind::Modifier));
        let filter_only = matches!(action, UiAction::PlacePage(_))
            || matches!(action, UiAction::FilterPlaces(_)) && self.inspected.is_none();
        let hand_before = self.game.hand.clone();
        let map_before = self.game.map_index;
        let was_encounter = matches!(self.game.phase, Phase::Encounter(_));
        let result =
            match action {
                UiAction::Locate(node) => {
                    if self.game.map().node(&node).is_some() {
                        self.finder.focus = Some(node.clone());
                        self.inspected = Some(node);
                    }
                    Ok(())
                }
                UiAction::FilterPlaces(filter) => {
                    self.finder.filter = filter;
                    self.finder.page = 0;
                    self.finder.focus = None;
                    self.inspected = None;
                    Ok(())
                }
                UiAction::PlacePage(page) => {
                    self.finder.page = page;
                    Ok(())
                }
                UiAction::Inspect(node) => {
                    self.inspected = Some(node);
                    Ok(())
                }
                UiAction::CloseInspection => {
                    self.inspected = None;
                    Ok(())
                }
                UiAction::FindPlayer => {
                    self.recenter = true;
                    Ok(())
                }
                UiAction::StoryNext => {
                    advance_story(&mut self.game);
                    Ok(())
                }
                UiAction::StoryBack => {
                    if matches!(story_scene(&self.game), Some(StoryScene::Arrival(_))) {
                        self.game.story_page = self.game.story_page.saturating_sub(1);
                    }
                    Ok(())
                }
                UiAction::ReplayStory => {
                    if self.game.nationality.is_some() {
                        self.game.story_page = 0;
                    }
                    Ok(())
                }
                UiAction::RollBus => self.game.roll_bus(),
                UiAction::SetTravelMode(mode) => self.game.set_travel_mode(mode),
                UiAction::Hand(i) => self.hand_click(i),
                UiAction::PlayPicked => match self.picked {
                    Some(i)
                        if matches!(self.game.phase, Phase::Encounter(_))
                            && self.game.hand.get(i).is_some_and(|id| {
                                self.data.cards[id].kind == CardKind::Modifier
                            }) =>
                    {
                        self.hand_click(i)
                    }
                    Some(i) => self.play(i),
                    None => Err(msg("ui-pick-a-card-first")),
                },
                UiAction::NodeOption(i) => self.game.choose_option(i),
                UiAction::Travel(n) => {
                    let result = self.game.travel(&n);
                    if result.is_ok() {
                        self.inspected = None;
                        self.finder.page = 0;
                        self.finder.focus = None;
                        self.recenter = true;
                    }
                    result
                }
                UiAction::Pass => self.game.encounter_pass(),
                UiAction::Flee => self.game.encounter_flee(),
                UiAction::Draft(i) => self.game.choose_draft(i),
                UiAction::Answer(i) => self.game.exam_answer(i),
                UiAction::NewGame => {
                    self.restart(self.data.clone(), ht_core::assets::time_seed());
                    Ok(())
                }
            };
        if let Err(e) = result {
            self.log.push_back(msg("error-message").arg("error", e));
        }
        if filter_only {
            self.dirty = true;
            return;
        }
        self.pull_log();
        if !was_encounter && matches!(self.game.phase, Phase::Encounter(_)) {
            self.recenter = true;
        }
        if self.game.map_index != map_before {
            self.inspected = None;
            self.finder.page = 0;
            self.finder.focus = None;
        }
        // Hand indices shift whenever cards are played or drawn.
        if self.game.hand != hand_before {
            self.picked = None;
            self.selected.clear();
        }
        if !matches!(self.game.phase, Phase::Encounter(_)) {
            self.selected.clear();
        }
        // Centre the camera on the student at the start of each turn.
        let marker = (self.game.round, self.game.map_index);
        if matches!(self.game.phase, Phase::Bus) && marker != self.turn_marker {
            self.turn_marker = marker;
            self.recenter = true;
        }
        self.dirty = true;
        if !presentation_only {
            self.map_dirty = true;
        }
    }

    pub(crate) fn restart(&mut self, data: Arc<GameData>, seed: u64) {
        self.replace_run(Game::new(data, seed));
    }
    pub(crate) fn replace_run(&mut self, game: Game) {
        self.data = game.data.clone();
        self.game = game;
        self.log.clear();
        self.inspected = None;
        self.finder = PlaceFinder::default();
        self.selected.clear();
        self.picked = None;
        self.turn_marker = (0, 0);
        self.recenter = true;
        self.pull_log();
        self.touch();
    }

    /// First click lifts a card out of the fan; clicking it again plays it.
    /// Modifiers in an encounter are toggled instead.
    pub(crate) fn hand_click(&mut self, i: usize) -> Result<(), UiText> {
        let card = &self.data.cards[self.game.hand.get(i).ok_or(msg("ui-no-such-card"))?];
        if matches!(self.game.phase, Phase::Encounter(_)) && card.kind == CardKind::Modifier {
            if card.roll_bonus == 0 {
                return Err(msg("ui-that-card-only-helps-the-bus"));
            }
            if let Some(pos) = self.selected.iter().position(|s| *s == i) {
                self.selected.remove(pos);
                if self.picked == Some(i) {
                    self.picked = None;
                }
            } else if self.selected.len() >= self.data.config.max_modifiers {
                return Err(msg("card-modifier-limit").arg("count",self.data.config.max_modifiers));
            } else {
                self.selected.push(i);
                self.picked = Some(i);
            }
            return Ok(());
        }
        if self.picked == Some(i) {
            self.play(i)
        } else {
            self.picked = Some(i);
            Ok(())
        }
    }

    pub(crate) fn play(&mut self, i: usize) -> Result<(), UiText> {
        let card = &self.data.cards[self.game.hand.get(i).ok_or(msg("ui-no-such-card"))?];
        match &self.game.phase {
            Phase::Bus => self.game.play_card(i),
            Phase::Encounter(_) => {
                let mods = if card.kind == CardKind::Help {
                    Vec::new()
                } else {
                    self.selected.clone()
                };
                self.game.encounter_play(i, &mods)
            }
            _ => Err(msg("card-not-now").arg("card",content("card",&card.id,"name",&card.name))),
        }
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;
    #[test]
    fn inspection_previews_without_spending_movement_then_confirmation_travels() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data.clone(), 1867);
        game.phase = Phase::Move { steps: 3 };
        let start = game.position.clone();
        let destination = game
            .destinations()
            .into_iter()
            .find(|(id, _)| id != &start)
            .unwrap()
            .0;
        let mut state = UiState {
            game,
            data,
            dirty: true,
            map_dirty: true,
            log: VecDeque::new(),
            selected: vec![],
            picked: None,
            last_size: Vec2::ZERO,
            recenter: false,
            turn_marker: (0, 0),
            inspected: None,
            finder: PlaceFinder::default(),
        };
        state.dispatch(UiAction::Inspect(destination.clone()));
        assert_eq!(state.game.position, start);
        assert_eq!(state.inspected.as_ref(), Some(&destination));
        assert!(matches!(state.game.phase, Phase::Move { steps: 3 }));
        state.dispatch(UiAction::FindPlayer);
        assert_eq!(state.game.position, start);
        assert!(state.recenter);
        state.dispatch(UiAction::Travel(destination.clone()));
        assert_eq!(state.game.position, destination);
        assert!(state.inspected.is_none());
    }
}
