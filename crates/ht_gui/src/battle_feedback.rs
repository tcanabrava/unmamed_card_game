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
    while let Some(event) = playback.pending.front() {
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
            None => match event.success {
                Some(true) => "battle-result-success",
                Some(false) => "battle-result-failure",
                None => "battle-result-hit",
            },
        };
        let detail = event.card.as_ref().map_or_else(
            || msg("battle-result-intent"),
            |id| {
                msg("battle-result-card")
                    .arg(
                        "card",
                        content("card", id, "name", &state.data.cards[id].name),
                    )
                    .arg(
                        "result",
                        msg(if event.success == Some(true) {
                            "battle-result-success"
                        } else {
                            "battle-result-failure"
                        }),
                    )
            },
        );
        outcomes.write(BattleOutcome {
            title: translate(msg(result)),
            detail: translate(detail),
            positive: event.result == Some(EncounterResult::Won) || event.success == Some(true),
        });
        for change in event.changes {
            let (target, label, harmful) = match change.stat {
                BattleStat::Resolve => (
                    Combatant::Opponent,
                    "battle-stat-resolve",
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
        playback.remaining = 3.2;
    }
    if playback.remaining == 0. && playback.pending.is_empty() && !presentation.busy() {
        playback.enemy = None;
    }
}
