//! Game-specific opponent artwork and battle visibility.
use crate::battle_actions::{FightActions, FightCommand};
use crate::prelude::*;
use bevy_fluent::Localization;
use ht_battle_view::{
    BattleAction, BattleDialog, BattleInputSystems, BattleView, BattleViewPlugin,
    BattleViewSystems, ControlPlace, Dialog, DialogControl, DialogText, Scenery, Stage,
};
pub struct BattlePlugin;
impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(BattleViewPlugin)
            .init_resource::<FightActions>()
            .init_resource::<crate::battle_feedback::BattlePlayback>()
            .init_resource::<crate::exam_view::ExamView>()
            .add_systems(
                Update,
                (
                    crate::exam_view::follow.before(battle_stage),
                    crate::exam_view::render.after(battle_stage),
                    crate::ending_view::render
                        .after(battle_stage)
                        .run_if(can_refresh_panels),
                )
                    .in_set(UiStage::Panels),
            )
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
pub(crate) fn art(enemy: &str) -> (&'static str, &str) {
    let background = match enemy {
        "jury" | "exam_proctor" | "thesis_supervisor" | "sabotaging_colleague" => "campus",
        "police" | "campaigner" | "beggar" | "gare_dealer" | "pickpocket"
        | "fake_collector" | "petition_scammer" => "street",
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
        // The campaign chips are put away during a fight.
        0.
    }
}

/// Change the header and the hand together, behind the closed curtain.
pub(crate) fn can_refresh_panels(
    state: Res<UiState>,
    travel: Res<TravelMotion>,
    playback: Res<crate::battle_feedback::BattlePlayback>,
    exam: Res<crate::exam_view::ExamView>,
) -> bool {
    !playback.resolving()
        && !exam.waiting()
        && !playback.transition.covering()
        && !(travel.busy() && matches!(state.game.phase, Phase::Encounter(_)))
}

pub(crate) fn battle_stage(
    state: Res<UiState>,
    motion: Res<TravelMotion>,
    exam: Res<crate::exam_view::ExamView>,
    window: Single<&Window>,
    mut view: ResMut<BattleView>,
    mut playback: ResMut<crate::battle_feedback::BattlePlayback>,
    mut wipe: ResMut<ht_battle_view::StageWipe>,
    options: Res<crate::battle_options::BattleOptions>,
    reduced: Res<ht_battle_view::ReducedMotion>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    assets: Res<AssetServer>,
    mut loading: Local<Vec<Handle<Image>>>,
) {
    let campaign = matches!(&state.game.phase, Phase::Encounter(e) if e.context != ht_core::game::Context::Practice);
    let enemy = match &state.game.phase {
        Phase::Encounter(enc) => Some(enc.enemy.as_str()),
        Phase::FinalExam(_) => Some("jury"),
        phase if exam.waiting() || crate::ending_view::before_the_jury(phase) => Some("jury"),
        _ => None,
    };
    // Load the pictures during the journey, before the stage is visible.
    if campaign
        && let Some(id) = enemy
        && playback.transition.showing.as_deref() != Some(id)
        && loading.is_empty()
    {
        let (place, actor) = art(id);
        loading.push(assets.load(format!("battle/backgrounds/{place}.png")));
        let other = match &state.game.phase {
            Phase::Encounter(enc) => enc.enemies().get(1).copied(),
            _ => None,
        };
        for name in ["student", actor].into_iter().chain(other) {
            if let Some((sheet, _)) = crate::battle_poses::frames::lookup(name) {
                loading.push(assets.load(format!("battle/characters/{sheet}-poses.png")));
            }
        }
    }
    let top = if playback.resolving() {
        playback.top
    } else {
        stage_top(&state)
    };
    let size = Vec2::new(
        (window.width() - RIGHT).max(0.),
        (window.height() - top).max(0.),
    );
    let instant = reduced.0
        || !(campaign
            || matches!(
                state.game.phase,
                Phase::Bus | Phase::Move { .. } | Phase::Node
            ));
    crate::battle_pair::trade_places(&state, &mut playback);
    let target = if motion.busy() { None } else { enemy };
    let skip = keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter);
    playback.follow_cast(&state.data);
    let resolving = playback.resolving();
    if !resolving && let Phase::Encounter(enc) = &state.game.phase {
        let cast = crate::battle_pair::Cast::of(&enc.fight, &state.data);
        if playback.cast != cast {
            playback.cast = cast;
        }
    }
    let shown = if resolving {
        // Only a fight has a cast; the ending belongs to whoever is left.
        if playback.cast.front.is_empty() || playback.ending.is_some() {
            playback.enemy.as_deref()
        } else {
            Some(playback.cast.front.as_str())
        }
    } else {
        playback.transition.advance(
            target,
            time.delta_secs() * options.timing.rate(),
            instant,
            skip,
        );
        playback.transition.showing.as_deref()
    };
    // The cast outlives the fight until the curtain has closed on it.
    let cast = Some(&playback.cast).filter(|cast| shown == Some(cast.front.as_str()));
    let behind = cast
        .filter(|_| matches!(state.game.phase, Phase::Encounter(_)) || playback.motion.busy())
        .and_then(|cast| cast.behind.as_deref());
    view.stage = shown.map(|enemy| Stage {
        companion: behind.map(|id| format!("battle/characters/{id}.png")),
        background: format!(
            "battle/backgrounds/{}.png",
            art(cast.map_or(enemy, |cast| &cast.place)).0
        ),
        scenery: scenery(art(cast.map_or(enemy, |cast| &cast.place)).0),
        ..stage_for(enemy, top, size)
    });
    wipe.set_if_neq(playback.transition.wipe(top, size.x));
    if !motion.busy() && !playback.transition.active() {
        loading.clear();
    }
}

pub(crate) fn stage_for(enemy: &str, top: f32, size: Vec2) -> Stage {
    let (background, character) = art(enemy);
    Stage {
        background: format!("battle/backgrounds/{background}.png"),
        player: "battle/characters/student.png".into(),
        opponent: format!("battle/characters/{character}.png"),
        companion: None,
        background_ratio: 1672. / 941.,
        player_ratio: 1.,
        opponent_ratio: if enemy == "jury" { 1217. / 1293. } else { 1. },
        top,
        size,
        bottom_clearance: if enemy == "jury" {
            0.
        } else {
            combat_fan(size + Vec2::Y * top).peek + 78.
        },
        scenery: scenery(background),
        // Posed fighters bring trimmed frames; the exam shows whole pictures.
        footing: if enemy == "jury" {
            [6. / 372., 16. / 1293.]
        } else {
            [0.; 2]
        },
    }
}

/// The floor line lies below the furniture painted where the fighters stand
/// (19% and 81% across), and the shadows run away from the painted light.
fn scenery(background: &str) -> Scenery {
    let (floor, zoom, shadow, light) = match background {
        "cafe" => (0.825, 1.12, (0.30, 0.20), (1., 0.93, 0.85)),
        "campus" => (0.775, 1.05, (0.34, 0.18), (1., 0.93, 0.86)),
        "housing" => (0.86, 1.10, (-0.30, 0.18), (1., 0.93, 0.86)),
        "market" => (0.79, 1.05, (0.10, 0.17), (0.90, 0.84, 0.90)),
        "office" => (0.81, 1.08, (0.34, 0.18), (1., 0.94, 0.87)),
        "street" => (0.79, 1.05, (0.32, 0.17), (0.99, 0.96, 0.93)),
        _ => (0.79, 1.05, (0., 0.26), (0.80, 0.72, 0.92)),
    };
    Scenery {
        floor,
        zoom,
        shadow: shadow.into(),
        light: Color::srgb(light.0, light.1, light.2),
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
            || playback
                .as_ref()
                .is_some_and(|p| p.busy() || p.rehearsal.is_some())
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
    hand: Query<(&FanCard, &UiAction)>,
) {
    if let (Some(playback), Some(presentation), Some(roller)) =
        (playback.as_ref(), presentation.as_ref(), roller.as_ref())
    {
        if playback.waits_for_roll(presentation, roller) {
            return;
        }
    }
    view.0 = None;
    let Some(fonts) = fonts else {
        return;
    };
    if motion.busy()
        || playback
            .as_ref()
            .is_some_and(|p| p.ending.is_some() || p.transition.active())
    {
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
            before.initial_resolve,
            translate(content("enemy", &before.enemy, "name", &enemy.name)),
            BattleFrame::Playing(&p.motion),
            &fonts,
            Vec2::new(window.width(), window.height()),
            p.top,
            revision(&state),
            vec![],
            None,
            &translate,
        ));
        let size = Vec2::new(window.width(), window.height() - p.top);
        let stage = stage_for(&before.enemy, p.top, size);
        if let Some(scene) = view.0.as_mut().and_then(|dialog| dialog.scene.as_mut()) {
            scene.companion = partner_name(before, &state.data, &translate).and_then(|name| {
                crate::battle_pair::plate(&clip.frame(), &stage, name, None, &translate)
            });
        }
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
                // On the figure itself.
                FightCommand::Aim => return None,
            };
            let (place, icon) = match action.command {
                FightCommand::Roll => (ControlPlace::Hand, Some(DIE.to_owned())),
                FightCommand::PlaySelected => (ControlPlace::Hand, None),
                _ => default(),
            };
            let key = match action.command {
                FightCommand::Roll => "Space",
                FightCommand::PlaySelected => "Enter",
                FightCommand::Pass => "P",
                FightCommand::Flee => "F",
                FightCommand::Aim => "Tab",
            };
            Some(DialogControl {
                place,
                icon,
                key: Some(key.to_owned()),
                action: action.id,
                label: translate(action.label.as_ref().map_or(default_label, msg)),
                hint: matches!(action.command, FightCommand::Roll)
                    .then(|| translate(msg("battle-d4-odds"))),
                enabled: action.enabled,
            })
        })
        .collect();
    let focus = state.picked.or_else(|| {
        hand.iter().find_map(|(card, action)| match action {
            UiAction::Hand(i) if card.hovered => Some(*i),
            _ => None,
        })
    });
    let candidate = focus
        .filter(|&i| i >= enc.locked_slots())
        .and_then(|i| game.hand.get(i))
        .map(|id| state.data.cards[id].battle);
    let mut dialog = fight_dialog(
        &enc.fight,
        &enc.enemy_plan,
        &state.data,
        enc.initial_resolve,
        translate(content("enemy", &enc.enemy, "name", &enemy.name)),
        BattleFrame::hand(
            candidate,
            playback.as_deref(),
            presentation.as_deref(),
            roller.as_deref(),
        ),
        &fonts,
        Vec2::new(window.width(), window.height()),
        top,
        revision(&state),
        controls,
        primary,
        &translate,
    );
    let resting = !presentation.as_ref().is_some_and(|p| p.busy());
    let aim = actions
        .0
        .iter()
        .find(|a| resting && a.enabled && matches!(a.command, FightCommand::Aim))
        .map(|a| DialogControl {
            place: default(),
            icon: None,
            key: Some("Tab".into()),
            hint: None,
            action: a.id,
            label: translate(msg(a.label.as_deref().unwrap_or("battle-aim"))),
            enabled: true,
        });
    let stage = stage_for(
        &enc.enemy,
        top,
        Vec2::new(window.width(), window.height() - top),
    );
    if let Some(scene) = &mut dialog.scene {
        scene.companion = partner_name(&enc.fight, &state.data, &translate)
            .and_then(|name| crate::battle_pair::plate(&enc.fight, &stage, name, aim, &translate));
    }
    // Explain the starting resources only until the first decision.
    if enc.round == 1
        && enc.player_state.actions_used == 0
        && let Some(season) = enc.season
        && state.data.battle_profile(season.chapter()).course_perk
    {
        let tier = translate(content(
            "season",
            season.id(),
            "name",
            format!("{season:?}"),
        ));
        dialog.details.push(DialogText {
            text: format!("{tier} · {}", translate(game.deck_style.perk())),
            size: 13. * (window.width() / 1280.).clamp(0.78, 1.08),
            color: GOLD,
            bold: false,
        });
    }
    if let Some(line) = clothes_line(game, enc, enc.round) {
        let (text, color, good) = line;
        let line = DialogText {
            text: translate(text),
            size: 13. * (window.width() / 1280.).clamp(0.78, 1.08),
            color,
            bold: true,
        };
        if good {
            dialog.details.push(line);
        } else {
            dialog.heading.push(line);
        }
    }
    view.0 = Some(dialog);
}

/// Why somebody starts behind a shield, while it can still matter: the text,
/// its colour, and whether it belongs to the student.
fn clothes_line(
    game: &Game,
    enc: &ht_core::game::Encounter,
    round: u32,
) -> Option<(UiText, Color, bool)> {
    use ht_core::data::Impression;
    if round != 1 || enc.context == ht_core::game::Context::Practice {
        return None;
    }
    let garment = game.garment()?;
    let (key, color, good) = match garment.impression(&enc.enemy) {
        Impression::Good => ("battle-impression-good", GOOD, true),
        Impression::Bad => ("battle-impression-bad", BAD, false),
        Impression::None => return None,
    };
    let name = content("garment", &garment.id, "name", &garment.name);
    Some((msg(key).arg("name", name), color, good))
}

fn partner_name(
    fight: &ht_battle::Fight,
    data: &GameData,
    tr: impl Fn(UiText) -> String,
) -> Option<String> {
    let id = &fight.partner.as_ref()?.enemy;
    Some(tr(content("enemy", id, "name", &data.enemies[id].name)))
}

/// The picture on the control that risks the opening actions.
pub(crate) const DIE: &str = "ui/icons/dice.png";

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

pub(crate) enum BattleFrame<'a> {
    Hand(Option<ht_battle::Card>),
    Die { concealed: bool },
    Rehearsing(&'a crate::battle_rehearsal::Rehearsal),
    Playing(&'a crate::battle_feedback::Motion),
}

impl<'a> BattleFrame<'a> {
    pub(crate) fn hand(
        candidate: Option<ht_battle::Card>,
        playback: Option<&'a crate::battle_feedback::BattlePlayback>,
        presentation: Option<&Presentation>,
        roller: Option<&DiceRoller>,
    ) -> Self {
        if let (Some(presentation), Some(roller)) = (presentation, roller)
            && presentation.busy()
        {
            return Self::Die {
                concealed: roller.busy() && !roller.revealed(),
            };
        }
        playback
            .and_then(|p| p.rehearsal.as_ref())
            .map_or(Self::Hand(candidate), Self::Rehearsing)
    }
}

pub(crate) fn fight_dialog(
    live: &ht_battle::Fight,
    plan: &[String],
    data: &GameData,
    max_enemy: i32,
    name: String,
    presentation: BattleFrame,
    fonts: &Fonts,
    size: Vec2,
    top: f32,
    revision: u64,
    mut controls: Vec<DialogControl>,
    primary: Option<u32>,
    tr: impl Fn(UiText) -> String,
) -> Dialog {
    use ht_battle::Side;
    // A card preview is a single legal play followed by a pass. Use the same
    // resolution as live combat, without drawing cards or touching the RNG.
    let single;
    let rehearsing = matches!(presentation, BattleFrame::Rehearsing(_));
    let die = matches!(presentation, BattleFrame::Die { .. });
    let concealed = matches!(presentation, BattleFrame::Die { concealed: true });
    let (motion, inspected) = match presentation {
        BattleFrame::Die { .. } => (None, None),
        BattleFrame::Playing(m) => (Some(m), None),
        BattleFrame::Rehearsing(plan) => (None, plan.last()),
        BattleFrame::Hand(card) => {
            single = card.and_then(|card| live.clone().play_recorded(Side::Player, card).ok());
            (None, single.as_ref())
        }
    };
    let candidate = inspected.map(|play| &play.after);
    let active = motion.and_then(|m| m.active());
    let frame = active.map(|a| a.frame());
    // Deadline damage would otherwise reveal the d4 through the incoming
    // total and striped HP bar while the die is still tumbling.
    let masked = concealed.then(|| {
        let mut masked = live.clone();
        masked.cards_left = 3;
        masked
    });
    let fight = frame.as_ref().or(masked.as_ref()).unwrap_or(live);
    let replying = active.is_some_and(|a| a.play.side == Side::Enemy);
    let visible_actions = fight.cards_left;
    if active.is_some() || rehearsing || die {
        controls.clear();
    }
    let line = |text: String, size, color, bold| DialogText {
        text,
        size,
        color,
        bold,
    };
    let scale = (size.x / 1280.).clamp(0.9, 1.08);
    let side = |name: String,
                hp,
                max_hp,
                m: &ht_battle::Modifiers,
                after_hp: i32,
                after: &ht_battle::Modifiers| {
        let heading = if after_hp != hp {
            format!("{name}  {hp} → {after_hp}")
        } else {
            format!("{name}  {hp}/{max_hp}")
        };
        let heading_size = (size.x / 1280.).clamp(0.85, 1.08) * 16.;
        let mut lines = vec![line(heading, heading_size, TEXT, true)];
        let stats = [
            ("battle-compact-shield", m.shield, after.shield),
            ("battle-compact-chain", m.combo, after.combo),
            ("battle-compact-weak", m.weak, after.weak),
            ("battle-compact-boost", m.temporary, after.temporary),
            ("battle-compact-grit", m.growth, after.growth),
            ("battle-compact-attack", m.power, after.power),
            ("battle-compact-files", m.files, after.files),
            ("battle-compact-allies", m.allies, after.allies),
            ("battle-compact-debt", m.debt, after.debt),
        ]
        .into_iter()
        .filter(|(_, n, future)| *n > 0 || *future > 0)
        .map(|(key, n, future)| {
            let stat = tr(msg(key).arg("n", n));
            if n == future {
                stat
            } else {
                format!("{stat} → {future}")
            }
        })
        .collect::<Vec<_>>();
        // Keep a stat's before/after values together when a combo changes
        // several counters. Allow more room on wide displays.
        let limit = if size.x < 1100. { 31 } else { 37 };
        let mut row = String::new();
        for stat in stats {
            if !row.is_empty() && row.chars().count() + 3 + stat.chars().count() > limit {
                lines.push(line(std::mem::take(&mut row), 14. * scale, GOLD, true));
            }
            if !row.is_empty() {
                row.push_str(" · ");
            }
            row.push_str(&stat);
        }
        if !row.is_empty() {
            lines.push(line(row, 14. * scale, GOLD, true));
        }
        lines
    };
    let (plan, preview, index) = match motion {
        Some(m) if replying => (
            m.plan.as_slice(),
            m.opening.as_ref().unwrap_or(fight),
            m.completed,
        ),
        _ => (plan, candidate.unwrap_or(fight), 0),
    };
    let signature = ht_core::game::Signature::find(preview.passive, plan);
    let mut footer = Vec::new();
    let mut tokens = String::new();
    let mut loss = 0;
    let intents = || plan.iter().map(|id| data.enemy_cards[id].battle);
    for (i, (id, r)) in plan.iter().zip(preview.forecast(intents())).enumerate() {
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
        let label = tr(move_label(k));
        let prefix = if replying && index == i { "▶ " } else { "" };
        if i > 0 {
            tokens.push_str(if signature.is_some_and(|(payoff, _)| payoff == i) {
                " → "
            } else {
                "   ›   "
            });
        }
        if i < index {
            tokens.push('✓');
        } else {
            tokens.push_str(&format!("{prefix}{label} {amount}"));
        }
        loss += r.damage;
        let title = tr(content("intent", id, "name", &card.name));
        let detail = tr(ht_core::message::battle_effect(k, &r));
        let perk = r.triggered != ht_battle::Passive::None;
        footer.push(line(
            format!("{title} · {detail}"),
            13. * scale,
            if perk { GOLD_INK } else { INK },
            false,
        ));
    }
    let mut second = None;
    if preview.partner.is_some() {
        // Both of them, each on a line of their own.
        loss = preview.incoming_damage(intents());
        let (_, replies) = preview.replies(intents());
        let other = partner_name(preview, data, &tr).unwrap_or_default();
        second = crate::battle_pair::second_plan(preview, &replies, &other, &tr);
        if !tokens.is_empty() {
            tokens = format!("{name}:  {tokens}");
        }
    }
    loss = (loss - (preview.patience - fight.patience)).max(0);
    let max_hp = data.config.battle_composure;
    let (summary, tint) = if let Some(next) = candidate {
        let previous = fight.incoming_damage(intents());
        if next.resolve == 0 && next.partner.is_none() {
            (msg("battle-preview-win"), GOOD_INK)
        } else if loss == next.patience {
            (msg("battle-preview-fatal").arg("loss", loss), BAD_INK)
        } else if previous != loss {
            (
                msg("battle-preview-change")
                    .arg("old", previous)
                    .arg("loss", loss),
                if loss < previous { GOOD_INK } else { BAD_INK },
            )
        } else {
            (msg("battle-preview-same").arg("loss", loss), GOLD_INK)
        }
    } else {
        let fatal = loss > 0 && loss >= fight.patience;
        if replying && loss == 0 {
            // Nothing more to come is not the same as nothing lost.
            (msg("battle-compact-reply"), INK)
        } else {
            (
                msg(if fatal {
                    "battle-incoming-fatal"
                } else {
                    "battle-compact-incoming"
                })
                .arg("round", fight.round)
                .arg("loss", loss),
                if fatal { BAD_INK } else { GOLD_INK },
            )
        }
    };
    let mut intent = vec![line(tr(summary), 16. * scale, tint, true)];
    if !tokens.is_empty() {
        intent.push(line(tokens, 15. * scale, INK, true));
    }
    if let Some(second) = second {
        intent.push(line(second, 15. * scale, INK, true));
    }
    if !replying && let Some((payoff, combo)) = signature.filter(|(i, _)| *i < footer.len()) {
        footer[payoff].color = GOLD_INK;
        footer.push(line(
            format!("{} · {}", tr(combo.name()), tr(combo.counter())),
            13. * scale,
            GOLD_INK,
            true,
        ));
    }
    let after = candidate.unwrap_or(fight);
    let budget = if rehearsing {
        tr(msg(if after.cards_left == 0 || after.resolve == 0 {
            "battle-rehearsal-done"
        } else {
            "battle-rehearsal"
        })
        .arg("n", fight.cards_left - after.cards_left)
        .arg("total", fight.cards_left))
    } else if let Some(face) = active.and_then(|a| a.reply.as_ref()) {
        // F1 holds the card here. The expanded forecast belongs to hand inspection.
        footer.clear();
        tr(msg(if !face.centered() {
            "battle-compact-reply"
        } else if face.waiting() {
            "battle-reply-continue"
        } else {
            "battle-reply-keys"
        }))
    } else if replying {
        tr(msg("battle-compact-reply"))
    } else {
        tr(msg("battle-compact-actions").arg("count", visible_actions))
    };
    if let Some(play) = inspected {
        let result = &play.result;
        let card = play.card;
        // Use the same row for the actual exchange instead of advertising
        // a generic file or ally bonus that might not apply to this hand.
        let rule = if result.shield_spent > 0 {
            let shield = result.shield_spent;
            let extra = result.bonus_damage;
            let trade = match card.twist {
                ht_battle::Twist::Appeal if extra > 0 => msg("battle-preview-cash-appeal")
                    .arg("files", play.before.player_state.files)
                    .arg("bonus", shield + extra),
                ht_battle::Twist::Rally if extra > 0 => {
                    msg("battle-preview-cash-rally").arg("extra", extra)
                }
                _ => msg("battle-preview-cash"),
            };
            Some(trade.arg("shield", shield))
        } else {
            ht_core::message::battle_twist(card.twist).map(|(_, rule)| rule)
        };
        if let Some(rule) = rule {
            intent.push(line(tr(rule), 14. * scale, GOLD_INK, true));
        }
    }
    if after.next_actions() < 3 && !replying && after.resolve > 0 {
        intent.push(line(
            tr(msg("battle-overtime-warning")),
            14. * scale,
            BAD_INK,
            true,
        ));
    }
    if fight.patience <= 0 || fight.resolve <= 0 {
        // Nobody is left to announce anything.
        intent.clear();
        footer.clear();
    }
    let mut heading = side(
        name,
        fight.resolve,
        max_enemy,
        &fight.enemy_state,
        after.resolve,
        &after.enemy_state,
    );
    let attacks = after.resolve > 0 && intents().any(|card| card.kind.is_attack());
    let appeal = inspected.is_some_and(|p| {
        p.result.triggered == ht_battle::Passive::Review && p.result.phase_shield == 0
    });
    let perk = if appeal {
        Some(msg("battle-review-denied"))
    } else if active.is_some() {
        ht_core::message::battle_passive(after.passive)
    } else {
        ht_core::message::battle_tactic(after, attacks)
    };
    if let Some(perk) = perk {
        let triggered = after.passive != fight.passive
            || active.is_some_and(|clip| {
                clip.play.result.triggered != ht_battle::Passive::None
                    && clip.elapsed >= clip.perk_contact()
            });
        let change = if attacks && candidate.is_some() {
            after.first_hit_bonus() - fight.first_hit_bonus()
        } else {
            0
        };
        let tint = if appeal || change < 0 {
            GOOD
        } else if change > 0 {
            BAD
        } else if triggered {
            GOLD
        } else {
            TEXT
        };
        heading.push(line(tr(perk), 13. * scale, tint, triggered || change != 0));
    }
    if active.is_none() && !die && after.resolve > 0 {
        for hint in ht_core::message::battle_pressure(after, attacks) {
            heading.push(line(tr(hint), 13. * scale, GOLD, false));
        }
    }
    let meters = [
        fight.patience as f32 / max_hp as f32,
        fight.resolve as f32 / max_enemy as f32,
    ];
    let mut details = side(
        tr(msg("battle-compact-student")),
        fight.patience,
        max_hp,
        &fight.player_state,
        fight.patience,
        &after.player_state,
    );
    if crate::battle_health::critical(meters) {
        details[0].text.insert_str(0, "♥  ");
        details[0].color = Color::srgb(1., 0.47, 0.42);
    }
    Dialog {
        revision,
        in_scene: true,
        meters: Some(meters),
        scene: Some(ht_battle_view::SceneHud {
            projected_loss: [
                loss as f32 / max_hp as f32,
                (fight.resolve - after.resolve) as f32 / max_enemy as f32,
            ],
            projected_shield: candidate.map(|f| f.player_state.shield),
            actions: if rehearsing {
                after.cards_left
            } else {
                visible_actions
            },
            pips: !replying,
            // Judged on the table as it stands, not on the card being previewed.
            danger: active.is_none() && !die && live.incoming_damage(intents()) >= live.patience,
            budget,
            primary,
            paper: CARD_FACE,
            // In line with the options button on the other side.
            corner: size - Vec2::new(18., 154.),
            companion: None,
            caption: active
                .filter(|a| {
                    !replying
                        || (a.reply.is_none()
                            && (a.signature.is_some()
                                || (a.saved_by_shield() && a.elapsed >= a.last_contact())))
                })
                .map(|a| {
                    if crate::battle_pair::one_down(&a.play) && a.elapsed >= a.last_contact() {
                        return line(tr(msg("battle-one-down")), 20. * scale, GOLD, true);
                    }
                    if let Some(combo) = a.signature {
                        if a.elapsed >= a.last_contact() && a.play.result.damage == 0 {
                            return line(tr(msg("battle-combo-denied")), 22. * scale, GOOD, true);
                        }
                        return line(tr(combo.name()), 20. * scale, GOLD, true);
                    }
                    if a.saved_by_shield() {
                        return line(
                            tr(msg("battle-shield-save")),
                            22. * scale,
                            crate::battle_combo::BLUE,
                            true,
                        );
                    }
                    let finisher = a.finisher().filter(|_| {
                        a.first_damage_index().is_some_and(|i| {
                            a.elapsed
                                >= crate::battle_feedback::CONTACT
                                    + i as f32 * crate::battle_feedback::SECOND
                        })
                    });
                    line(
                        finisher.map_or_else(|| a.name.clone(), |kind| tr(kind.title())),
                        if finisher.is_some() {
                            22. * scale
                        } else {
                            18. * scale
                        },
                        GOLD,
                        true,
                    )
                }),
        }),
        left: 16.,
        top: top + 11.,
        width: (size.x - 32.).max(120.),
        max_height: (size.y - top - combat_fan(size).peek - 33.).max(120.),
        regular: fonts.regular.clone(),
        bold: fonts.bold.clone(),
        accent: if rehearsing {
            crate::battle_rehearsal::VIOLET
        } else {
            GOLD
        },
        heading,
        details,
        intent,
        controls,
        footer,
    }
}

#[cfg(test)]
mod dialog_tests {
    use super::*;
    fn inspect(fight: &ht_battle::Fight, plan: &[&str], card: Option<ht_battle::Card>) -> Dialog {
        inspect_frame(fight, plan, BattleFrame::Hand(card))
    }

    fn inspect_frame(fight: &ht_battle::Fight, plan: &[&str], frame: BattleFrame) -> Dialog {
        static DATA: std::sync::OnceLock<GameData> = std::sync::OnceLock::new();
        let data = DATA.get_or_init(|| {
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap()
        });
        fight_dialog(
            fight,
            &plan.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            data,
            20,
            "Test".into(),
            frame,
            &Fonts {
                regular: default(),
                bold: default(),
            },
            Vec2::new(1280., 800.),
            36.,
            0,
            vec![],
            None,
            |message| message.english(),
        )
    }

    #[test]
    fn deadline_cannot_spoil_the_tumbling_die() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight =
            ht_battle::Fight::start("test", 20, 12, vec!["read_my_book".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.pressure.deadline = 2;
        for face in 1..=4 {
            fight.cards_left = face;
            let plan = ["read_my_book"];
            let hidden = inspect_frame(&fight, &plan, BattleFrame::Die { concealed: true });
            assert_eq!(hidden.scene.unwrap().projected_loss[0], 10. / 12.);
            let shown = inspect_frame(&fight, &plan, BattleFrame::Die { concealed: false });
            assert_eq!(
                shown.scene.unwrap().projected_loss[0],
                (4 + 2 * face) as f32 / 12.
            );
        }
    }

    #[test]
    fn preview_trades_defense_for_damage_without_spending_an_action() {
        use ht_battle::{Card, CardKind, Fight, Side};
        let mut rng = ht_core::rng::Rng::new(1867);
        let mut fight = Fight::start("test", 20, 12, vec!["read_my_book".into()], &mut rng);
        fight.prepare_round(&mut rng);
        let plan = ["read_my_book"];
        let guard = Card::new(CardKind::Defense, 3);
        let cash = Card::new(CardKind::CashIn, 2);
        let preview = inspect(&fight, &plan, Some(guard));
        assert!(preview.intent[0].text.contains("4 → 1"));
        assert_eq!(preview.scene.unwrap().projected_shield, Some(3));
        assert_eq!(fight.cards_left, 3);
        fight.play(Side::Player, guard).unwrap();
        fight.enemy_state.shield = 2;
        let preview = inspect(&fight, &plan, Some(cash));
        assert!(preview.intent[0].text.contains("1 → 4"));
        assert!(preview.heading[0].text.contains("20 → 16"));
        let hud = preview.scene.unwrap();
        assert_eq!(hud.projected_loss, [4. / 12., 4. / 20.]);
        assert_eq!(hud.projected_shield, Some(0));
        assert_eq!(
            (
                fight.cards_left,
                fight.player_state.shield,
                fight.enemy_state.shield
            ),
            (2, 3, 2)
        );
        fight.resolve = 1;
        let lethal = inspect(&fight, &plan, Some(cash));
        assert!(lethal.intent[0].text.contains("NO REPLY"));
        assert!(lethal.footer.is_empty());
        assert_eq!(lethal.scene.unwrap().projected_loss, [0., 1. / 20.]);
        fight.cards_left = 0;
        assert!(inspect(&fight, &plan, Some(cash)) == inspect(&fight, &plan, None));
    }

    #[test]
    fn cash_preview_counts_only_resources_in_the_hand() {
        use ht_battle::{Card, CardKind, Fight, Twist};
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["read_my_book".into()], &mut rng);
        f.prepare_round(&mut rng);
        f.player_state.shield = 5;
        let mut cash = Card::new(CardKind::CashIn, 2);
        cash.twist = Twist::Appeal;
        let rule = |f: &Fight, card| {
            inspect(f, &["read_my_book"], Some(card)).intent[2]
                .text
                .clone()
        };
        assert_eq!(rule(&f, cash), "Spend 5 shield → +5 attack");
        f.player_state.files = 1;
        assert_eq!(rule(&f, cash), "Spend 5 shield + 1 file → +7 attack");
        f.player_state.files = 2;
        assert_eq!(rule(&f, cash), "Spend 5 shield + 2 files → +9 attack");
        f.player_state.allies = 2;
        cash.twist = Twist::Rally;
        assert_eq!(rule(&f, cash), "Spend 5 shield · Allies add +2");
    }

    #[test]
    fn preview_shows_appeal_spend_and_the_new_boss_phase_without_mutation() {
        use ht_battle::{Card, CardKind, Fight, Passive, Twist};
        let mut rng = ht_core::rng::Rng::new(115);
        let mut fight = Fight::start("test", 20, 12, vec!["read_my_book".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.resolve = 14;
        fight.player_state.files = 1;
        fight.passive = Passive::Review;
        let mut appeal = Card::new(CardKind::Attack, 2);
        appeal.twist = Twist::Appeal;
        let before = fight.clone();
        let preview = inspect(&fight, &["read_my_book"], Some(appeal));
        assert!(preview.heading[0].text.contains("14 → 10"));
        assert!(preview.heading[1].text.contains("Shield 0 → 3"));
        assert!(preview.heading[2].text.contains("Viva"));
        assert!(preview.details[1].text.contains("Files 1 → 0"));
        assert!(preview.intent[0].text.contains("4 → 5"));
        assert!(preview.intent[2].text.contains("Spend all files"));
        assert_eq!(fight, before);
    }

    #[test]
    fn preview_shows_opposite_costs_for_the_second_attack_card() {
        use ht_battle::{Card, CardKind, Fight, Passive, Side};
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["read_my_book".into()], &mut rng);
        f.prepare_round(&mut rng);
        f.round = 4;
        let double = Card::new(CardKind::DoubleStrike, 1);
        f.play(Side::Player, double).unwrap();
        let plan = ["read_my_book"];
        f.passive = Passive::Impound;
        let fine = inspect(&f, &plan, Some(double));
        assert!(fine.heading.last().unwrap().text.contains("First fine +2"));
        assert_eq!(fine.heading.last().unwrap().color, BAD);
        assert!(fine.intent[0].text.contains("4 → 6"));
        assert!(fine.footer[0].text.contains("includes +2"));
        f.passive = Passive::Tenure;
        assert!(
            inspect(&f, &plan, None)
                .heading
                .last()
                .unwrap()
                .text
                .contains("1/2")
        );
        let met = inspect(&f, &plan, Some(double));
        assert_eq!(met.heading.last().unwrap().color, GOOD);
        assert!(met.intent[0].text.contains("6 → 4"));
        assert_eq!(f.player_state.attack_cards, 1);
    }

    #[test]
    fn lethal_forecast_and_current_low_health_are_independent() {
        use ht_battle::{Card, CardKind, Fight};
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 4, vec!["read_my_book".into()], &mut rng);
        f.prepare_round(&mut rng);
        let plan = ["read_my_book"];
        let lethal = inspect(&f, &plan, None);
        assert!(lethal.intent[0].text.contains("LETHAL REPLY"));
        assert_eq!(lethal.intent[0].color, BAD_INK);
        assert!(!lethal.details[0].text.contains('♥'));
        f.patience = 3;
        let guard = inspect(&f, &plan, Some(Card::new(CardKind::Defense, 4)));
        assert!(guard.details[0].text.contains('♥'));
        assert_eq!(guard.meters.unwrap()[0], 0.25);
        assert_eq!(guard.intent[0].color, GOOD_INK);
        assert!(!guard.intent[0].text.contains("LETHAL"));
    }

    #[test]
    fn signature_hint_tracks_the_visible_payoff() {
        use ht_battle::{Card, CardKind, Fight, Passive};
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["read_my_book".into()], &mut rng);
        f.prepare_round(&mut rng);
        f.passive = Passive::Tenure;
        f.enemy_cards_left = 2;
        let plan = ["broken_projector", "read_my_book"];
        let dialog = inspect(&f, &plan, None);
        assert!(dialog.intent[1].text.contains('→'));
        assert_eq!(dialog.footer[1].color, GOLD_INK);
        assert!(dialog.footer[2].text.contains("Paywall to Graduation"));
        let win = inspect(&f, &plan, Some(Card::new(CardKind::Attack, 20)));
        assert!(win.footer.is_empty());
        assert_eq!(inspect(&f, &["read_my_book"], None).footer.len(), 1);
        f.resolve = 0;
        assert!(inspect(&f, &plan, None).intent.is_empty());
    }

    #[test]
    fn plan_details_include_only_the_perks_that_trigger() {
        use ht_battle::{Fight, Passive};
        let mut rng = ht_core::rng::Rng::new(115);
        let mut fight = Fight::start("test", 20, 12, vec!["only_luxembourgish".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.passive = Passive::Deposit;
        let guard = inspect(&fight, &["only_luxembourgish"], None);
        assert!(guard.footer[0].text.contains("Next hit +2"));
        assert_eq!(guard.footer[0].color, GOLD_INK);
        fight.passive = Passive::Tenure;
        let grit = inspect(&fight, &["attendance_mandatory"], None);
        assert!(grit.footer[0].text.contains("Shield +1"));
        fight.passive = Passive::Surcharge;
        let plan = ["mandatory_tip"];
        assert_eq!(inspect(&fight, &plan, None).footer[0].color, INK);
        fight.player_state.weak = 1;
        let fine = inspect(&fight, &plan, None);
        assert!(fine.footer[0].text.contains("Surcharge included"));
        assert_eq!(fine.scene.unwrap().projected_loss[0], 4. / 12.);
    }

    fn street_encounter() -> (UiState, RunChooser) {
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
            skip_opening: false,
        };
        let chooser = RunChooser::new(
            &state,
            std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")),
        );
        (state, chooser)
    }

    #[test]
    fn arrival_waits_for_travel_and_skip_does_not_roll_the_d4() {
        use crate::battle_feedback::BattlePlayback;
        let (state, chooser) = street_encounter();
        let before = serde_json::to_value(state.game.snapshot().unwrap()).unwrap();
        let mut travel = TravelMotion::default();
        travel.start(vec![Vec3::ZERO, Vec3::X * 100.]);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(state)
            .insert_resource(chooser)
            .insert_resource(travel)
            .init_resource::<BattlePlayback>()
            .init_resource::<BattleView>()
            .init_resource::<crate::exam_view::ExamView>()
            .init_resource::<ht_battle_view::StageWipe>()
            .init_resource::<ht_battle_view::ReducedMotion>()
            .init_resource::<crate::battle_options::BattleOptions>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Exploration>()
            .init_resource::<CameraControl>()
            .init_resource::<SaveSession>()
            .add_systems(Update, (handle_keys, battle_stage).chain());
        app.world_mut().spawn(Window::default());
        app.update();
        assert!(app.world().resource::<BattleView>().stage.is_none());
        assert!(!app.world().resource::<BattlePlayback>().busy());
        app.world_mut()
            .resource_mut::<TravelMotion>()
            .place(Vec3::X * 100.);
        app.update();
        assert!(app.world().resource::<BattleView>().stage.is_none());
        assert!(
            app.world()
                .resource::<BattlePlayback>()
                .transition
                .covering()
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert!(app.world().resource::<BattleView>().stage.is_some());
        assert!(!app.world().resource::<BattlePlayback>().busy());
        let state = app.world().resource::<UiState>();
        assert_eq!(
            before,
            serde_json::to_value(state.game.snapshot().unwrap()).unwrap()
        );
        assert!(state.picked.is_none());
        // A separate press is required to take the risk.
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::Space);
        app.update();
        assert!(matches!(&app.world().resource::<UiState>().game.phase,
            Phase::Encounter(e) if e.opening_locked));
    }

    #[test]
    fn adapter_preserves_controls_and_rejects_stale_events() {
        let (state, chooser) = street_encounter();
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
