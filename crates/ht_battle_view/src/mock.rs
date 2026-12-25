//! JSON mock battles for previewing dialog ideas without a game engine.
use crate::{BattleAction, Dialog, DialogControl, DialogText};
use bevy::prelude::*;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MockScenario {
    pub title: String,
    pub initial: String,
    #[serde(default = "panel_width")]
    pub width: f32,
    #[serde(default)]
    pub in_scene: bool,
    pub stage: Option<MockStage>,
    pub states: BTreeMap<String, MockState>,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MockStage {
    pub background: String,
    pub player: String,
    pub opponent: String,
    #[serde(default = "background_ratio")]
    pub background_ratio: f32,
    #[serde(default = "actor_ratio")]
    pub player_ratio: f32,
    #[serde(default = "actor_ratio")]
    pub opponent_ratio: f32,
}
fn background_ratio() -> f32 {
    16. / 9.
}
fn actor_ratio() -> f32 {
    2. / 3.
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MockFeedback {
    pub title: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default = "enabled")]
    pub positive: bool,
    #[serde(default)]
    pub impacts: Vec<MockImpact>,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MockImpact {
    pub target: crate::Combatant,
    pub amount: i32,
    pub label: String,
    #[serde(default = "enabled")]
    pub harmful: bool,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MockState {
    #[serde(default)]
    pub heading: Vec<MockText>,
    #[serde(default)]
    pub intent: Vec<MockText>,
    #[serde(default)]
    pub details: Vec<MockText>,
    #[serde(default)]
    pub footer: Vec<MockText>,
    #[serde(default)]
    pub actions: Vec<MockAction>,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MockText {
    pub text: String,
    #[serde(default = "text_size")]
    pub size: f32,
    #[serde(default = "white")]
    pub color: [f32; 3],
    #[serde(default)]
    pub bold: bool,
}
fn panel_width() -> f32 {
    520.
}
fn text_size() -> f32 {
    16.
}
fn white() -> [f32; 3] {
    [0.9, 0.9, 0.9]
}
fn enabled() -> bool {
    true
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MockAction {
    pub id: u32,
    pub label: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
    /// Omit to emit an action without changing the state.
    pub next: Option<String>,
    pub feedback: Option<MockFeedback>,
}
impl MockScenario {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let data = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Self::parse(&data).map_err(|error| format!("{}: {error}", path.display()))
    }
    pub fn parse(data: &str) -> Result<Self, String> {
        let scenario: Self = serde_json::from_str(data).map_err(|error| error.to_string())?;
        scenario.validate()?;
        Ok(scenario)
    }
    fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() || !self.states.contains_key(&self.initial) {
            return Err("A mock needs a title and an initial state that exists".into());
        }
        if !self.width.is_finite() || !(120. ..=2000.).contains(&self.width) {
            return Err("Mock width must be between 120 and 2000 pixels".into());
        }
        if let Some(stage) = &self.stage {
            if [&stage.background, &stage.player, &stage.opponent]
                .iter()
                .any(|path| path.trim().is_empty())
                || [
                    stage.background_ratio,
                    stage.player_ratio,
                    stage.opponent_ratio,
                ]
                .iter()
                .any(|ratio| !ratio.is_finite() || *ratio <= 0.)
            {
                return Err("Stage assets and aspect ratios must be valid".into());
            }
        }
        for (name, state) in &self.states {
            let mut ids = BTreeSet::new();
            for action in &state.actions {
                if action.label.trim().is_empty() || !ids.insert(action.id) {
                    return Err(format!(
                        "State {name}: action labels must be nonempty and IDs unique"
                    ));
                }
                if let Some(next) = &action.next
                    && !self.states.contains_key(next)
                {
                    return Err(format!(
                        "State {name}: action {} targets missing state {next}",
                        action.id
                    ));
                }
            }
            for text in state
                .heading
                .iter()
                .chain(&state.intent)
                .chain(&state.details)
                .chain(&state.footer)
            {
                if !text.size.is_finite()
                    || !(1. ..=96.).contains(&text.size)
                    || text
                        .color
                        .iter()
                        .any(|value| !value.is_finite() || !(0. ..=1.).contains(value))
                {
                    return Err(format!("State {name}: invalid font size or RGB color"));
                }
            }
        }
        Ok(())
    }
}
#[derive(Resource)]
pub struct MockBattle {
    scenario: MockScenario,
    state: String,
    revision: u64,
}
impl MockBattle {
    pub fn new(scenario: MockScenario) -> Result<Self, String> {
        scenario.validate()?;
        Ok(Self {
            state: scenario.initial.clone(),
            scenario,
            revision: 1,
        })
    }
    pub fn state(&self) -> &str {
        &self.state
    }
    pub fn reset(&mut self) {
        self.state = self.scenario.initial.clone();
        self.revision += 1;
    }
    /// Replace only after validation; old queued actions become obsolete.
    pub fn replace(&mut self, scenario: MockScenario) -> Result<(), String> {
        scenario.validate()?;
        self.state = scenario.initial.clone();
        self.scenario = scenario;
        self.revision += 1;
        Ok(())
    }
    pub fn act(&mut self, event: BattleAction) -> bool {
        if event.revision != self.revision {
            return false;
        }
        let Some(action) = self.scenario.states[&self.state]
            .actions
            .iter()
            .find(|action| action.id == event.action && action.enabled)
        else {
            return false;
        };
        if let Some(next) = &action.next {
            self.state = next.clone();
        }
        self.revision += 1;
        true
    }
    pub fn feedback(&self, event: BattleAction) -> Option<MockFeedback> {
        if event.revision != self.revision {
            return None;
        }
        self.scenario.states[&self.state]
            .actions
            .iter()
            .find(|action| action.id == event.action && action.enabled)?
            .feedback
            .clone()
    }
    pub fn stage(&self, size: Vec2) -> Option<crate::Stage> {
        self.scenario.stage.as_ref().map(|stage| crate::Stage {
            background: stage.background.clone(),
            player: stage.player.clone(),
            opponent: stage.opponent.clone(),
            background_ratio: stage.background_ratio,
            player_ratio: stage.player_ratio,
            opponent_ratio: stage.opponent_ratio,
            top: 0.,
            size,
            bottom_clearance: 0.,
            ..default()
        })
    }
    pub fn dialog(&self, size: Vec2, regular: Handle<Font>, bold: Handle<Font>) -> Dialog {
        let state = &self.scenario.states[&self.state];
        let lines = |source: &[MockText]| {
            source
                .iter()
                .map(|line| DialogText {
                    text: line.text.clone(),
                    size: line.size,
                    color: Color::srgb(line.color[0], line.color[1], line.color[2]),
                    bold: line.bold,
                })
                .collect()
        };
        Dialog {
            revision: self.revision,
            in_scene: self.scenario.in_scene,
            meters: None,
            scene: None,
            left: 24.,
            top: 24.,
            width: if self.scenario.in_scene {
                (size.x - 48.).max(120.)
            } else {
                self.scenario.width.min((size.x - 48.).max(120.))
            },
            max_height: (size.y - 48.).max(120.),
            regular,
            bold,
            accent: Color::srgb(0.8, 0.65, 0.25),
            heading: lines(&state.heading),
            intent: lines(&state.intent),
            details: lines(&state.details),
            footer: lines(&state.footer),
            controls: state
                .actions
                .iter()
                .map(|action| DialogControl {
                    place: default(),
                    icon: None,
                    key: None,
                    hint: None,
                    action: action.id,
                    label: action.label.clone(),
                    enabled: action.enabled,
                })
                .collect(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = include_str!("../fixtures/negotiation.json");
    #[test]
    fn fixture_transitions_reset_and_rejects_stale_and_disabled_actions() {
        let mut battle = MockBattle::new(MockScenario::parse(SOURCE).unwrap()).unwrap();
        let dialog = battle.dialog(Vec2::new(800., 600.), default(), default());
        assert!(!battle.act(BattleAction {
            revision: dialog.revision,
            action: 30
        }));
        assert!(battle.act(BattleAction {
            revision: dialog.revision,
            action: 10
        }));
        assert_eq!(battle.state(), "counteroffer");
        assert!(!battle.act(BattleAction {
            revision: dialog.revision,
            action: 20
        }));
        battle.reset();
        assert_eq!(battle.state(), "opening");
    }
    #[test]
    fn reload_invalidates_old_buttons_and_bad_replacements_keep_the_current_state() {
        let mut battle = MockBattle::new(MockScenario::parse(SOURCE).unwrap()).unwrap();
        let old = battle
            .dialog(Vec2::splat(800.), default(), default())
            .revision;
        let mut invalid = MockScenario::parse(SOURCE).unwrap();
        invalid.initial = "missing".into();
        assert!(battle.replace(invalid).is_err());
        assert!(battle.act(BattleAction {
            revision: old,
            action: 10
        }));
        battle
            .replace(MockScenario::parse(SOURCE).unwrap())
            .unwrap();
        assert_eq!(battle.state(), "opening");
        assert!(!battle.act(BattleAction {
            revision: old,
            action: 10
        }));
        MockScenario::parse(include_str!("../fixtures/crowded.json")).unwrap();
    }
    #[test]
    fn screen_fixture_exposes_feedback_only_for_current_actions() {
        let scenario =
            MockScenario::parse(include_str!("../fixtures/screen-feedback.json")).unwrap();
        let mut battle = MockBattle::new(scenario).unwrap();
        let dialog = battle.dialog(Vec2::new(1000., 800.), default(), default());
        assert!(dialog.in_scene);
        assert!(battle.stage(Vec2::new(1000., 800.)).is_some());
        let event = BattleAction {
            revision: dialog.revision,
            action: 1,
        };
        let feedback = battle.feedback(event).unwrap();
        assert_eq!(feedback.impacts[0].target, crate::Combatant::Opponent);
        assert_eq!(feedback.impacts[0].amount, -1);
        assert!(battle.act(event));
        assert!(battle.feedback(event).is_none());
    }
    #[test]
    fn invalid_targets_duplicate_actions_and_unknown_fields_are_rejected() {
        let mut value: serde_json::Value = serde_json::from_str(SOURCE).unwrap();
        value["states"]["opening"]["actions"][0]["next"] = "missing".into();
        assert!(MockScenario::parse(&value.to_string()).is_err());
        let mut value: serde_json::Value = serde_json::from_str(SOURCE).unwrap();
        value["states"]["opening"]["actions"][1]["id"] = 10.into();
        assert!(MockScenario::parse(&value.to_string()).is_err());
        let mut value: serde_json::Value = serde_json::from_str(SOURCE).unwrap();
        value["surprise"] = true.into();
        assert!(MockScenario::parse(&value.to_string()).is_err());
    }
}
