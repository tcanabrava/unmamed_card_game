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
            .add_plugins(crate::battle_poses::ShowcasePlugin)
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
                    .in_set(UiStage::Presentation)
                    .after(crate::battle_feedback::present)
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
        "jury" | "exam_proctor" | "thesis_supervisor" | "sabotaging_colleague" => "campus",
        "police" => "street",
        "landlord" => "housing",
        "housing_office" | "shift_manager" => "office",
        "christmas_vendor" => "market",
        "expensive_waiter" | "aggressive_drunk" => "cafe",
        _ => "grund",
    };
    (background, enemy)
}
pub(crate) fn stage_top(state: &UiState) -> f32 {
    if matches!(&state.game.phase, Phase::Encounter(e) if e.context == ht_core::game::Context::Practice)
    {
        40.
    } else {
        TOP
    }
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
    let top = if playback.busy() {
        playback.top
    } else {
        stage_top(&state)
    };
    let size = Vec2::new(
        (window.width() - RIGHT).max(0.),
        (window.height() - top).max(0.),
    );
    view.stage = enemy.map(|enemy| stage_for(enemy, top, size));
}

pub(crate) fn stage_for(enemy: &str, top: f32, size: Vec2) -> Stage {
    let (background, character) = art(enemy);
    Stage {
        background: format!("battle/backgrounds/{background}.png"),
        player: "battle/characters/student.png".into(),
        opponent: format!("battle/characters/{character}.png"),
        background_ratio: 1672. / 941.,
        player_ratio: 1.,
        opponent_ratio: if enemy == "jury" { 1217. / 1293. } else { 1. },
        top,
        size,
    }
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
    playback: Option<Res<crate::battle_feedback::BattlePlayback>>,
    presentation: Res<Presentation>,
    motion: Res<TravelMotion>,
    mut chooser: ResMut<RunChooser>,
    browser: Res<PileBrowser>,
    actions: Res<FightActions>,
) {
    for event in events.read() {
        if !matches!(state.game.phase, Phase::Encounter(_))
            || event.revision != revision(&state)
            || playback.as_ref().is_some_and(|p| p.busy())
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
    if let (Some(playback), Some(presentation), Some(roller)) =
        (playback.as_ref(), presentation, roller)
    {
        if playback.waits_for_roll(&presentation, &roller) {
            return;
        }
    }
    view.0 = None;
    let Some(fonts) = fonts else {
        return;
    };
    if motion.busy() {
        return;
    }
    let game = &state.game;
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
    if let Some(p) = playback.as_ref()
        && let Some(clip) = p.motion.active()
    {
        let before = &clip.play.before;
        let enemy = &state.data.enemies[&before.enemy];
        view.0 = Some(fight_dialog(
            before,
            &p.motion.plan,
            &state.data,
            enemy.resolve,
            translate(content("enemy", &before.enemy, "name", &enemy.name)),
            Some(&p.motion),
            &fonts,
            Vec2::new(window.width(), window.height()),
            p.top,
            revision(&state),
            vec![],
            None,
            translate,
        ));
        return;
    }
    let Phase::Encounter(enc) = &game.phase else {
        return;
    };
    let enemy = &state.data.enemies[&enc.enemy];
    let top = stage_top(&state);
    let primary = actions
        .0
        .iter()
        .find(|a| matches!(a.command, FightCommand::Pass))
        .map(|a| a.id);
    let controls = actions
        .0
        .iter()
        .filter_map(|action| {
            let default_label = match action.command {
                FightCommand::Roll => {
                    if enc.opening_locked {
                        return None;
                    }
                    msg("battle-roll-d4")
                }
                FightCommand::PlaySelected => {
                    if enc.cards_left == 0 {
                        return None;
                    }
                    let id = state.picked.and_then(|index| game.hand.get(index))?;
                    msg("battle-play-selected").arg(
                        "card",
                        content("card", id, "name", &state.data.cards[id].name),
                    )
                }
                FightCommand::Pass => msg("battle-end-turn"),
                FightCommand::Flee => msg("ui-flee"),
            };
            Some(DialogControl {
                action: action.id,
                label: translate(action.label.as_ref().map_or(default_label, msg)),
                enabled: action.enabled,
            })
        })
        .collect();
    view.0 = Some(fight_dialog(
        &enc.fight,
        &enc.enemy_plan,
        &state.data,
        enemy.resolve,
        translate(content("enemy", &enc.enemy, "name", &enemy.name)),
        None,
        &fonts,
        Vec2::new(window.width(), window.height()),
        top,
        revision(&state),
        controls,
        primary,
        translate,
    ));
}

pub(crate) fn move_label(kind: ht_battle::CardKind) -> UiText {
    use ht_battle::CardKind::*;
    msg(match kind {
        Attack => "battle-compact-strike",
        Defense => "battle-compact-defense",
        CashIn => "battle-compact-cash",
        DoubleStrike => "battle-compact-double",
        PowerTrip => "battle-compact-power",
        WebSearch => "battle-compact-rush",
        Expose => "battle-compact-expose",
    })
}

pub(crate) fn fight_dialog(
    live: &ht_battle::Fight,
    plan: &[String],
    data: &GameData,
    max_enemy: i32,
    name: String,
    motion: Option<&crate::battle_feedback::Motion>,
    fonts: &Fonts,
    size: Vec2,
    top: f32,
    revision: u64,
    mut controls: Vec<DialogControl>,
    primary: Option<u32>,
    tr: impl Fn(UiText) -> String,
) -> Dialog {
    use ht_battle::{CardKind, Side};
    let active = motion.and_then(|m| m.active());
    let frame = active.map(|a| a.frame());
    let fight = frame.as_ref().unwrap_or(live);
    let replying = active.is_some_and(|a| a.play.side == Side::Enemy);
    if active.is_some() {
        controls.clear();
    }
    let line = |text: String, size, color, bold| DialogText {
        text,
        size,
        color,
        bold,
    };
    let scale = (size.x / 1280.).clamp(0.78, 1.08);
    let side = |name: String, hp, max_hp, m: &ht_battle::Modifiers| {
        let heading = if size.x < 1100. {
            format!("{name}  {hp}/{max_hp}")
        } else {
            format!("{name}    {hp} / {max_hp}")
        };
        let heading_size = (size.x / 1280.).clamp(0.69, 1.08) * 18.;
        let mut lines = vec![line(heading, heading_size, TEXT, true)];
        let stats = [
            ("battle-compact-shield", m.shield),
            ("battle-compact-chain", m.combo),
            ("battle-compact-weak", m.weak),
            ("battle-compact-boost", m.temporary),
            ("battle-compact-grit", m.growth),
            ("battle-compact-attack", m.power),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(key, n)| tr(msg(key).arg("n", n)))
        .collect::<Vec<_>>();
        if !stats.is_empty() {
            lines.push(line(stats.join("   ·   "), 15. * scale, GOLD, true));
        }
        lines
    };
    let (plan, preview, index) = match motion {
        Some(m) if replying => (
            m.plan.as_slice(),
            m.opening.as_ref().unwrap_or(fight),
            m.completed,
        ),
        _ => (plan, fight, 0),
    };
    let mut footer = Vec::new();
    let mut tokens = Vec::new();
    let mut loss = 0;
    for (i, (id, r)) in plan
        .iter()
        .zip(preview.forecast(plan.iter().map(|id| data.enemy_cards[id].battle)))
        .enumerate()
    {
        let card = &data.enemy_cards[id];
        let k = card.battle.kind;
        let mut amount = card.battle.power.to_string();
        if k.is_attack() {
            amount = r
                .hits
                .iter()
                .map(|h| (h.damage + h.blocked).to_string())
                .collect::<Vec<_>>()
                .join("+");
        }
        let label = if k == CardKind::Attack {
            "✦".to_owned()
        } else {
            tr(move_label(k))
        };
        let prefix = if replying && index == i { "▶ " } else { "" };
        tokens.push(if i < index {
            "✓".to_owned()
        } else {
            format!("{prefix}{label} {amount}")
        });
        loss += r.damage;
        let title = tr(content("intent", id, "name", &card.name));
        let detail = if k.is_attack() {
            format!("{label} {amount}")
        } else {
            tr(battle_card_text(card.battle))
        };
        footer.push(line(
            format!("{title} · {detail}"),
            13. * scale,
            TEXT,
            false,
        ));
    }
    loss = (loss - (preview.patience - fight.patience)).max(0);
    let max_hp = data.config.battle_composure;
    let intent = vec![
        line(
            tr(msg("battle-compact-incoming")
                .arg("round", fight.round)
                .arg("loss", loss)),
            16. * scale,
            GOLD,
            true,
        ),
        line(tokens.join("   ›   "), 15. * scale, TEXT, true),
    ];
    let budget = if replying {
        tr(msg("battle-compact-reply"))
    } else {
        tr(msg("battle-compact-actions").arg("count", fight.cards_left))
    };
    let mut heading = side(name, fight.resolve, max_enemy, &fight.enemy_state);
    if let Some(perk) = ht_core::message::battle_passive(fight.passive) {
        heading.push(line(tr(perk), 14. * scale, TEXT, false));
    }
    Dialog {
        revision,
        in_scene: true,
        meters: Some([
            fight.patience as f32 / max_hp as f32,
            fight.resolve as f32 / max_enemy as f32,
        ]),
        scene: Some(ht_battle_view::SceneHud {
            projected_loss: loss as f32 / max_hp as f32,
            actions: fight.cards_left,
            budget,
            primary,
            caption: active.map(|a| {
                let finisher = a.finisher().filter(|_| {
                    a.first_damage_index().is_some_and(|i| {
                        a.elapsed
                            >= crate::battle_feedback::CONTACT
                                + i as f32 * crate::battle_feedback::SECOND
                    })
                });
                line(
                    finisher.map_or_else(|| a.name.clone(), |key| tr(msg(key))),
                    if finisher.is_some() {
                        22. * scale
                    } else {
                        18. * scale
                    },
                    if replying {
                        Color::srgb(1., 0.6, 0.5)
                    } else {
                        GOLD
                    },
                    true,
                )
            }),
        }),
        left: 16.,
        top: top + 16.,
        width: (size.x - 32.).max(120.),
        max_height: (size.y - top - combat_height(size) - 36.).max(120.),
        regular: fonts.regular.clone(),
        bold: fonts.bold.clone(),
        accent: GOLD,
        heading,
        details: side(
            tr(msg("battle-compact-student")),
            fight.patience,
            max_hp,
            &fight.player_state,
        ),
        intent,
        controls,
        footer,
    }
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
