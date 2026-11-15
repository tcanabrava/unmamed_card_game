//! Translate exact rules feedback and synchronize visuals with the dice reveal.
use crate::prelude::*;
use bevy_fluent::Localization;
use ht_battle_view::{BattleImpact, BattleOutcome, Combatant, FeedbackTheme};
use ht_core::game::{BattleExchange, BattleStat, EncounterResult};
#[derive(Resource, Default)]
pub(crate) struct BattlePlayback {
    pub enemy: Option<String>,
    pending: VecDeque<BattleExchange>,
    remaining: f32,
}
impl BattlePlayback {
    pub fn busy(&self) -> bool {
        !self.pending.is_empty() || self.remaining > 0.
    }
    pub fn waits_for_roll(&self, presentation: &Presentation, roller: &DiceRoller) -> bool {
        self.pending
            .front()
            .and_then(|event| event.roll_sequence)
            .is_some_and(|sequence| !presentation.feedback_ready(sequence, roller))
    }
}
pub(crate) fn capture(
    mut state: ResMut<UiState>,
    mut playback: ResMut<BattlePlayback>,
    mut theme: ResMut<FeedbackTheme>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    mut identity: Local<Option<(usize, u64, usize)>>,
) {
    let current = (
        Arc::as_ptr(&state.data) as usize,
        state.game.seed,
        state.game.map_index,
    );
    if *identity != Some(current) {
        *playback = BattlePlayback::default();
        *identity = Some(current);
        // Loading or opening a bot fixture must not replay old presentation events.
        state.game.drain_battle_feedback();
    }
    for event in state.game.drain_battle_feedback() {
        playback.enemy = Some(event.enemy.clone());
        playback.pending.push_back(event);
    }
    if let Some(fonts) = fonts {
        theme.font = fonts.bold.clone();
    }
    theme.viewport = Vec2::new(window.width(), window.height());
    theme.top = TOP;
}
pub(crate) fn present(
    mut playback: ResMut<BattlePlayback>,
    presentation: Res<Presentation>,
    roller: Res<DiceRoller>,
    time: Res<Time>,
    state: Res<UiState>,
    catalog: Option<Res<Localization>>,
    mut outcomes: MessageWriter<BattleOutcome>,
    mut impacts: MessageWriter<BattleImpact>,
) {
    playback.remaining = (playback.remaining - time.delta_secs()).max(0.);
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
    while playback.remaining == 0. {
        let Some(event) = playback.pending.front() else {
            break;
        };
        if event
            .roll_sequence
            .is_some_and(|sequence| !presentation.feedback_ready(sequence, &roller))
        {
            break;
        }
        let event = playback.pending.pop_front().unwrap();
        let result = match event.result {
            Some(EncounterResult::Won) => "battle-result-victory",
            Some(EncounterResult::Lost) => "battle-result-defeat",
            Some(EncounterResult::Fled) => "battle-result-retreat",
            None => match event.kind {
                Some(ht_battle::CardKind::Attack) if event.changes.is_empty() => {
                    "battle-result-blocked"
                }
                Some(ht_battle::CardKind::Attack) => {
                    if event.opponent {
                        "battle-result-hit"
                    } else {
                        "battle-result-attack"
                    }
                }
                Some(ht_battle::CardKind::Defense) => "battle-result-defense",
                Some(ht_battle::CardKind::PowerTrip) => "battle-result-power-trip",
                _ => "battle-result-web-search",
            },
        };
        let name = event.card.as_ref().map(|id| {
            if event.opponent {
                content("intent", id, "name", &state.data.enemy_cards[id].name)
            } else {
                content("card", id, "name", &state.data.cards[id].name)
            }
        });
        let detail = name.map_or_else(
            || event.detail.clone(),
            |name| {
                msg("battle-card-result")
                    .arg("card", name)
                    .arg("effect", event.detail.clone())
            },
        );
        outcomes.write(BattleOutcome {
            title: translate(msg(result)),
            detail: translate(detail),
            positive: match event.result {
                Some(EncounterResult::Won) => true,
                Some(EncounterResult::Lost) => false,
                Some(EncounterResult::Fled) => true,
                None if event.kind == Some(ht_battle::CardKind::Attack) => {
                    let landed = event.changes.iter().any(|change| {
                        matches!(change.stat, BattleStat::Resolve | BattleStat::Composure)
                            && change.amount < 0
                    });
                    landed != event.opponent
                }
                None => !event.opponent,
            },
        });
        for change in event.changes {
            let (target, label, harmful) = match change.stat {
                BattleStat::Resolve => (
                    Combatant::Opponent,
                    "battle-stat-resolve",
                    change.amount < 0,
                ),
                BattleStat::Shield => (Combatant::Player, "battle-stat-shield", false),
                BattleStat::EnemyShield => (Combatant::Opponent, "battle-stat-shield", false),
                BattleStat::Growth => (Combatant::Player, "battle-stat-growth", false),
                BattleStat::EnemyGrowth => (Combatant::Opponent, "battle-stat-growth", false),
                BattleStat::Power => (Combatant::Player, "battle-stat-power", false),
                BattleStat::EnemyPower => (Combatant::Opponent, "battle-stat-power", false),
                BattleStat::Composure => (
                    Combatant::Player,
                    "battle-stat-composure",
                    change.amount < 0,
                ),
                BattleStat::Money => (Combatant::Player, "battle-stat-money", change.amount < 0),
                BattleStat::Grades => (Combatant::Player, "battle-stat-grades", change.amount < 0),
                BattleStat::Social => (Combatant::Player, "battle-stat-social", change.amount < 0),
                BattleStat::Credits => {
                    (Combatant::Player, "battle-stat-credits", change.amount < 0)
                }
                BattleStat::Housing => {
                    (Combatant::Player, "battle-stat-housing", change.amount < 0)
                }
                BattleStat::Rent => (Combatant::Player, "battle-stat-rent", change.amount > 0),
            };
            impacts.write(BattleImpact {
                target,
                amount: change.amount,
                label: translate(msg(label)),
                harmful,
            });
        }
        playback.remaining = if event.result.is_some() { 3.2 } else { 1.2 };
        break;
    }
    if playback.remaining == 0. && playback.pending.is_empty() && !presentation.busy() {
        playback.enemy = None;
    }
}
