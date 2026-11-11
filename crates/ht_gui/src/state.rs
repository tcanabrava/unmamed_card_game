//! UI state (the `Game` plus what the UI remembers) and how actions are dispatched.

use crate::prelude::*;

#[derive(Resource)]
pub(crate) struct UiState {
    pub(crate) game: Game,
    pub(crate) data: Arc<GameData>,
    /// UI needs rebuilding.
    pub(crate) dirty: bool,
    /// Map entities need rebuilding.
    pub(crate) map_dirty: bool,
    pub(crate) log: VecDeque<String>,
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

#[derive(Resource)]
pub(crate) struct MapAssets {
    pub(crate) circle: Handle<Mesh>,
}

#[derive(Component)]
pub(crate) struct UiRoot;

#[derive(Component)]
pub(crate) struct MapRoot;

#[derive(Component)]
pub(crate) struct Tooltip;

#[derive(Component, Clone, Debug)]
pub(crate) enum UiAction {
    RollBus,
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
}

/// Map (JSON, y down) → world (y up).
pub(crate) fn world(pos: [f32; 2]) -> Vec2 {
    Vec2::new(pos[0], -pos[1])
}

impl UiState {
    pub(crate) fn pull_log(&mut self) {
        for line in self.game.drain_log() {
            for l in line.lines() {
                self.log.push_back(l.to_string());
            }
        }
        while self.log.len() > LOG_KEEP {
            self.log.pop_front();
        }
    }

    pub(crate) fn touch(&mut self) {
        self.dirty = true;
        self.map_dirty = true;
    }

    pub(crate) fn dispatch(&mut self, action: UiAction) {
        let hand_before = self.game.hand.clone();
        let result = match action {
            UiAction::RollBus => self.game.roll_bus(),
            UiAction::Hand(i) => self.hand_click(i),
            UiAction::PlayPicked => match self.picked {
                Some(i) => self.play(i),
                None => Err("Pick a card first.".into()),
            },
            UiAction::NodeOption(i) => self.game.choose_option(i),
            UiAction::Travel(n) => self.game.travel(&n),
            UiAction::Pass => self.game.encounter_pass(),
            UiAction::Flee => self.game.encounter_flee(),
            UiAction::Draft(i) => self.game.choose_draft(i),
            UiAction::Answer(i) => self.game.exam_answer(i),
            UiAction::NewGame => {
                self.game = Game::new(self.data.clone(), ht_core::assets::time_seed());
                self.log.clear();
                self.turn_marker = (0, 0);
                Ok(())
            }
        };
        if let Err(e) = result {
            self.log.push_back(format!("✗ {e}"));
        }
        self.pull_log();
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
        self.touch();
    }

    /// First click lifts a card out of the fan; clicking it again plays it.
    /// Modifiers in an encounter are toggled instead.
    pub(crate) fn hand_click(&mut self, i: usize) -> Result<(), String> {
        let card = &self.data.cards[self.game.hand.get(i).ok_or("No such card.")?];
        if matches!(self.game.phase, Phase::Encounter(_)) && card.kind == CardKind::Modifier {
            if card.roll_bonus == 0 {
                return Err("That card only helps the bus.".into());
            }
            if let Some(pos) = self.selected.iter().position(|s| *s == i) {
                self.selected.remove(pos);
            } else if self.selected.len() >= self.data.config.max_modifiers {
                return Err(format!(
                    "At most {} modifiers per roll.",
                    self.data.config.max_modifiers
                ));
            } else {
                self.selected.push(i);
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

    pub(crate) fn play(&mut self, i: usize) -> Result<(), String> {
        let card = &self.data.cards[self.game.hand.get(i).ok_or("No such card.")?];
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
            _ => Err(format!("“{}” can't be played right now.", card.name)),
        }
    }
}
