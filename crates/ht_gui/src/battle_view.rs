//! Game-specific opponent artwork and battle visibility.
use crate::battle_actions::{FightActions, FightCommand};
use crate::prelude::*;
use bevy_fluent::Localization;
use ht_battle_view::{
    BattleAction, BattleDialog, BattleInputSystems, BattleView, BattleViewPlugin,
    BattleViewSystems, Dialog, DialogControl, DialogText, Stage,
};
pub struct BattlePlugin;
impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(BattleViewPlugin)
            .init_resource::<FightActions>()
            .init_resource::<crate::battle_feedback::BattlePlayback>()
            .configure_sets(Update, BattleViewSystems.in_set(UiStage::Presentation))
            .add_systems(
                Update,
                crate::battle_feedback::capture
                    .in_set(UiStage::Panels)
                    .before(battle_stage)
                    .before(describe_dialog),
            )
            .add_systems(
                Update,
                crate::battle_feedback::present
                    .in_set(UiStage::Presentation)
                    .after(ht_dice_view::DiceViewSystems)
                    .before(BattleViewSystems),
            )
            .configure_sets(Update, BattleInputSystems.in_set(UiStage::Input))
            .add_systems(
                Update,
                apply_battle_actions
                    .in_set(UiStage::Input)
                    .after(BattleInputSystems)
                    .before(handle_clicks)
                    .before(handle_keys),
            )
            .add_systems(
                Update,
                describe_dialog
                    .in_set(UiStage::Panels)
                    .before(BattleViewSystems),
            )
            .add_systems(
                Update,
                battle_stage
                    .in_set(UiStage::Panels)
                    .before(BattleViewSystems),
            );
    }
}
fn art(enemy: &str) -> (&'static str, &str) {
    let background = match enemy {
        "landlord" => "housing",
        "housing_office" => "office",
        "police" => "street",
        "aggressive_drunk" | "expensive_waiter" => "cafe",
        "christmas_vendor" => "market",
        _ => "campus",
    };
    (background, enemy)
}
fn battle_stage(
    state: Res<UiState>,
    motion: Res<TravelMotion>,
    window: Single<&Window>,
    mut view: ResMut<BattleView>,
    playback: Res<crate::battle_feedback::BattlePlayback>,
) {
    let enemy = if motion.busy() {
        playback.enemy.as_deref()
    } else {
        match &state.game.phase {
            Phase::Encounter(enc) => Some(enc.enemy.as_str()),
            Phase::FinalExam(_) => Some("jury"),
            _ => playback.enemy.as_deref(),
        }
    };
    view.stage = enemy.map(|enemy| {
        let (background, character) = art(enemy);
        Stage {
            background: format!("battle/backgrounds/{background}.png"),
            player: "battle/characters/student.png".into(),
            opponent: format!("battle/characters/{character}.png"),
            background_ratio: 1672. / 941.,
            player_ratio: 2. / 3.,
            opponent_ratio: if enemy == "jury" {
                1217. / 1293.
            } else {
                2. / 3.
            },
            top: TOP,
            size: Vec2::new(
                (window.width() - RIGHT).max(0.),
                (window.height() - TOP).max(0.),
            ),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_opponent_has_art() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        for id in data.enemies.keys().map(String::as_str).chain(["jury"]) {
            let (background, character) = art(id);
            for path in [
                format!("backgrounds/{background}"),
                format!("characters/{character}"),
            ] {
                assert!(
                    std::path::Path::new(concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../assets/battle"
                    ))
                    .join(format!("{path}.png"))
                    .exists(),
                    "missing {path}"
                );
            }
        }
    }
}

fn revision(state: &UiState) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    format!(
        "{:?}",
        (
            state.game.seed,
            state.game.round,
            &state.game.phase,
            &state.game.hand,
            state.picked,
            &state.selected
        )
    )
    .hash(&mut hash);
    hash.finish()
}
fn apply_battle_actions(
    mut events: MessageReader<BattleAction>,
    mut state: ResMut<UiState>,
    presentation: Res<Presentation>,
    motion: Res<TravelMotion>,
    mut chooser: ResMut<RunChooser>,
    browser: Res<PileBrowser>,
    actions: Res<FightActions>,
) {
    for event in events.read() {
        if !matches!(state.game.phase, Phase::Encounter(_))
            || event.revision != revision(&state)
            || presentation.busy()
            || motion.busy()
            || chooser.open
            || browser.open.is_some()
            || story_active(&state.game)
        {
            continue;
        }
        let Some(action) = actions.command(event.action) else {
            continue;
        };
        state.dispatch(action);
        chooser.consume_keys = true;
        break;
    }
}
fn describe_dialog(
    state: Res<UiState>,
    motion: Res<TravelMotion>,
    fonts: Option<Res<Fonts>>,
    catalog: Option<Res<Localization>>,
    window: Single<&Window>,
    mut view: ResMut<BattleDialog>,
    actions: Res<FightActions>,
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
    presentation: Option<Res<Presentation>>,
    roller: Option<Res<DiceRoller>>,
) {
    if let (Some(playback), Some(presentation), Some(roller)) = (playback, presentation, roller) {
        if playback.waits_for_roll(&presentation, &roller) {
            return;
        }
    }
    view.0 = None;
    let Some(fonts) = fonts else {
        return;
    };
    let Phase::Encounter(enc) = &state.game.phase else {
        return;
    };
    if motion.busy() {
        return;
    }
    let game = &state.game;
    let enemy = &state.data.enemies[&enc.enemy];
    let intent = &state.data.enemy_cards[&enc.intent];
    let translate = |message: UiText| {
        catalog
            .as_ref()
            .filter(|catalog| !catalog.is_empty())
            .map_or_else(
                || message.english(),
                |catalog| {
                    message
                        .resolve(catalog)
                        .replace(['\u{2068}', '\u{2069}'], "")
                },
            )
    };
    let line = |message: UiText, size, color, bold| DialogText {
        text: translate(message),
        size,
        color,
        bold,
    };
    let heading = vec![
        line(
            msg("encounter-enemy").arg("name", content("enemy", &enc.enemy, "name", &enemy.name)),
            24.,
            BAD,
            true,
        ),
        line(
            content("enemy", &enc.enemy, "text", &enemy.text),
            13.,
            DIM,
            false,
        ),
        line(
            msg("encounter-stats")
                .arg("resolve", enc.resolve.max(0))
                .arg("max-resolve", enemy.resolve)
                .arg(
                    "resolve-pips",
                    pips(enc.resolve.max(0), enemy.resolve, '■', '□'),
                )
                .arg("patience", enc.patience.max(0))
                .arg("max-patience", enemy.patience)
                .arg(
                    "patience-pips",
                    pips(enc.patience.max(0), enemy.patience, '●', '○'),
                ),
            16.,
            TEXT,
            true,
        ),
    ];
    let intent_lines = vec![
        line(
            msg("encounter-intent").arg(
                "intent",
                content("intent", &enc.intent, "name", &intent.name),
            ),
            16.,
            TEXT,
            true,
        ),
        line(
            content("intent", &enc.intent, "text", &intent.text),
            13.,
            TEXT,
            false,
        ),
        line(
            msg("encounter-hit").arg("effects", effects_text(&intent.effects)),
            13.,
            BAD,
            true,
        ),
    ];
    let mut details = Vec::new();
    if !state.selected.is_empty() {
        let names = text_list(
            state
                .selected
                .iter()
                .filter_map(|index| game.hand.get(*index))
                .map(|id| content("card", id, "name", &state.data.cards[id].name)),
        );
        details.push(line(
            msg("encounter-selected-modifiers")
                .arg("count", state.selected.len())
                .arg("limit", state.data.config.max_modifiers)
                .arg("names", names),
            13.,
            GOLD,
            false,
        ));
    }
    let controls = actions
        .0
        .iter()
        .filter_map(|action| {
            let default_label = match action.command {
                FightCommand::PlaySelected => {
                    let id = state.picked.and_then(|index| game.hand.get(index))?;
                    let card = &state.data.cards[id];
                    msg(match card.kind {
                        CardKind::Modifier => "card-remove",
                        CardKind::Help => "card-use-help",
                        CardKind::Action => "card-use-action",
                    })
                    .arg("card", content("card", id, "name", &card.name))
                }
                FightCommand::Pass => msg("ui-pass"),
                FightCommand::Flee => msg("ui-flee"),
            };
            Some(DialogControl {
                action: action.id,
                label: translate(action.label.as_ref().map_or(default_label, msg)),
                enabled: action.enabled,
            })
        })
        .collect();
    view.0 = Some(Dialog {
        revision: revision(&state),
        in_scene: true,
        left: 16.,
        top: TOP + 20.,
        width: (window.width() - 32.).max(120.),
        max_height: (window.height() - TOP - CARD_PEEK - 40.).max(120.),
        regular: fonts.regular.clone(),
        bold: fonts.bold.clone(),
        accent: palette(&game.season().id).accent,
        heading,
        intent: intent_lines,
        details,
        controls,
        footer: vec![],
    });
}

#[cfg(test)]
mod dialog_tests {
    use super::*;
    #[test]
    fn adapter_preserves_controls_and_rejects_stale_events() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data.clone(), 1867);
        game.roll_bus().unwrap();
        game.travel("rue_strasbourg").unwrap();
        assert!(matches!(game.phase, Phase::Encounter(_)));
        let state = UiState {
            game,
            data,
            inspected: None,
            finder: default(),
            dirty: true,
            map_dirty: true,
            log: default(),
            selected: vec![],
            picked: None,
            last_size: Vec2::ZERO,
            recenter: false,
            turn_marker: (0, 0),
        };
        let chooser = RunChooser::new(
            &state,
            std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")),
        );
        let mut app = App::new();
        app.insert_resource(state)
            .insert_resource(chooser)
            .init_resource::<TravelMotion>()
            .init_resource::<Presentation>()
            .init_resource::<PileBrowser>()
            .init_resource::<BattleDialog>()
            .insert_resource(
                FightActions::parse(r#"[{"id":91,"command":"pass"},{"id":19,"command":"flee"}]"#)
                    .unwrap(),
            )
            .insert_resource(Fonts {
                regular: default(),
                bold: default(),
            })
            .add_message::<BattleAction>()
            .add_systems(Update, (describe_dialog, apply_battle_actions).chain());
        app.world_mut().spawn(Window::default());
        app.update();
        let dialog = app.world().resource::<BattleDialog>().0.as_ref().unwrap();
        assert!(!dialog.heading[0].text.is_empty());
        assert_eq!(
            dialog
                .controls
                .iter()
                .map(|control| control.action)
                .collect::<Vec<_>>(),
            [91, 19]
        );
        let token = dialog.revision;
        app.world_mut().write_message(BattleAction {
            revision: token,
            action: 91,
        });
        app.update();
        let after = revision(app.world().resource::<UiState>());
        assert_ne!(token, after);
        app.world_mut().write_message(BattleAction {
            revision: token,
            action: 91,
        });
        app.update();
        assert_eq!(revision(app.world().resource::<UiState>()), after);
    }
}
