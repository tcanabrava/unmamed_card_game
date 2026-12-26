//! Host-owned JSON control definitions. JSON selects registered commands, never executes code.
use crate::prelude::*;
use serde::Deserialize;
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FightCommand {
    PlaySelected,
    Roll,
    Pass,
    Flee,
    /// Turn to the other one of two enemies.
    Aim,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FightAction {
    pub id: u32,
    pub command: FightCommand,
    /// Optional Fluent message ID; selected-card labels are dynamic by default.
    pub label: Option<String>,
    #[serde(default = "enabled")]
    pub enabled: bool,
}
fn enabled() -> bool {
    true
}
#[derive(Resource)]
pub(crate) struct FightActions(pub Vec<FightAction>);
impl Default for FightActions {
    fn default() -> Self {
        Self::load(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/battle/actions.json"
        ))
        .expect("valid default fight actions")
    }
}
impl FightActions {
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let contents = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Self::parse(&contents).map_err(|error| format!("{}: {error}", path.display()))
    }
    pub(crate) fn parse(contents: &str) -> Result<Self, String> {
        let actions: Vec<FightAction> =
            serde_json::from_str(contents).map_err(|error| error.to_string())?;
        let mut ids = BTreeSet::new();
        for action in &actions {
            if !ids.insert(action.id)
                || action
                    .label
                    .as_ref()
                    .is_some_and(|label| label.trim().is_empty())
            {
                return Err("Fight action IDs must be unique and labels nonempty".into());
            }
        }
        Ok(Self(actions))
    }
    pub fn command(&self, id: u32) -> Option<UiAction> {
        self.0
            .iter()
            .find(|action| action.id == id && action.enabled)
            .map(|action| match action.command {
                FightCommand::PlaySelected => UiAction::PlayPicked,
                FightCommand::Roll => UiAction::RollBattle,
                FightCommand::Pass => UiAction::Pass,
                FightCommand::Flee => UiAction::Flee,
                FightCommand::Aim => UiAction::Aim,
            })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn action_ids_and_order_are_configurable_and_disabled_commands_are_not_dispatched() {
        let actions = FightActions::parse(
            r#"[{"id":77,"command":"flee"},{"id":12,"command":"pass","enabled":false}]"#,
        )
        .unwrap();
        assert_eq!(actions.0[0].id, 77);
        assert!(matches!(actions.command(77), Some(UiAction::Flee)));
        assert!(actions.command(12).is_none());
        assert!(actions.command(0).is_none());
        assert!(
            FightActions::parse(r#"[{"id":1,"command":"pass"},{"id":1,"command":"flee"}]"#)
                .is_err()
        );
        assert!(FightActions::parse(r#"[{"id":1,"command":"unknown"}]"#).is_err());
    }
}
