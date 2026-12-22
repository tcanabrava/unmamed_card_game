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
    pub motion: Motion,
    pub top: f32,
    pub winner: Option<Side>,
}
impl BattlePlayback {
    pub fn busy(&self) -> bool {
        !self.pending.is_empty() || self.remaining > 0. || self.motion.busy()
    }
    pub fn hold_hand(&self) -> bool {
        self.remaining > 0.
            || self
                .pending
                .iter()
                .any(|e| e.opponent || e.result.is_some())
            || self
                .motion
                .active()
                .is_some_and(|a| a.play.side == Side::Enemy || a.play.after.resolve <= 0)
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
    if !playback.busy() && matches!(state.game.phase, Phase::Encounter(_)) {
        playback.top = crate::battle_view::stage_top(&state);
        playback.winner = None;
    }
    if let Some(fonts) = fonts {
        theme.font = fonts.bold.clone();
    }
    theme.viewport = Vec2::new(window.width(), window.height());
    theme.top = playback.top;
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
    playback.motion.advance(time.delta_secs(), &mut impacts);
    if playback.motion.busy() {
        return;
    }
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
        let mut event = playback.pending.pop_front().unwrap();
        if let Some(play) = event.play.take() {
            let id = event.card.as_ref().unwrap();
            let name = if event.opponent {
                content("intent", id, "name", &state.data.enemy_cards[id].name)
            } else {
                content("card", id, "name", &state.data.cards[id].name)
            };
            playback.motion.push(translate(name), play);
            // Defer rewards and the victory panel until the last contact.
            if event.result.is_some() {
                playback.pending.push_front(event);
            }
            return;
        }
        let Some(result) = event.result else { continue };
        let title = match result {
            EncounterResult::Won => "battle-result-victory",
            EncounterResult::Lost => "battle-result-defeat",
            EncounterResult::Fled => "battle-result-retreat",
        };
        playback.motion.opening = None;
        playback.winner = match result {
            EncounterResult::Won => Some(Side::Player),
            EncounterResult::Lost => Some(Side::Enemy),
            EncounterResult::Fled => None,
        };
        playback.remaining = 2.;
        outcomes.write(BattleOutcome {
            duration: playback.remaining,
            title: translate(msg(title)),
            detail: translate(event.detail.clone()),
            positive: result == EncounterResult::Won,
        });
        for change in event.changes {
            let (target, label, harmful) = match change.stat {
                BattleStat::Resolve
                | BattleStat::Shield
                | BattleStat::EnemyShield
                | BattleStat::Growth
                | BattleStat::EnemyGrowth
                | BattleStat::Power
                | BattleStat::EnemyPower
                | BattleStat::Composure => continue,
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
        break;
    }
    if playback.remaining == 0. && playback.pending.is_empty() && !presentation.busy() {
        playback.enemy = None;
        if let Phase::Encounter(enc) = &state.game.phase {
            playback.motion.remember(
                &enc.fight,
                &enc.enemy_plan,
                state.data.enemies[&enc.enemy].resolve,
            );
        }
    }
}

use ht_battle::{CardKind, Fight, PlayedCard, Side, Standing};

pub(crate) const CONTACT: f32 = 0.31;
pub(crate) const SECOND: f32 = 0.15;

pub(crate) struct Clip {
    pub name: String,
    pub play: PlayedCard,
    pub elapsed: f32,
}

impl Clip {
    pub fn first_damage_index(&self) -> Option<usize> {
        self.play.result.hits.iter().position(|hit| hit.damage > 0)
    }

    /// Only call out a combo when the attack actually lands.
    pub fn finisher(&self) -> Option<&'static str> {
        let p = &self.play;
        if p.side != Side::Player || p.result.damage == 0 {
            return None;
        }
        let m = &p.before.player_state;
        match p.card.kind {
            CardKind::CashIn if p.result.shield_spent >= 3 && m.combo >= 3 => {
                Some("battle-finisher-tax")
            }
            CardKind::DoubleStrike if m.temporary > 0 && p.result.hits.len() == 2 => {
                Some("battle-finisher-coffee")
            }
            _ if m.combo >= 3 => Some("battle-finisher-paperwork"),
            _ => None,
        }
    }

    pub fn last_contact(&self) -> f32 {
        CONTACT
            + if self.play.result.hits.len() == 2 {
                SECOND
            } else {
                0.
            }
    }

    fn duration(&self) -> f32 {
        if self.play.after.standing() != Standing::Continues {
            return self.last_contact() + 0.90;
        }
        if self.finisher().is_some() {
            return self.last_contact() + 0.49;
        }
        if self.play.result.triggered != ht_battle::Passive::None {
            return self.last_contact() + 0.4;
        }
        0.53 + if self.play.result.hits.len() > 1 {
            SECOND
        } else {
            0.
        }
    }

    /// Show the exact resolved state, withholding the second contact until it lands.
    pub fn frame(&self) -> Fight {
        let p = &self.play;
        if self.elapsed < CONTACT {
            let mut view = p.before.clone();
            view.cards_left = p.after.cards_left;
            view.opening_locked = true;
            if p.result.shield_spent > 0 && self.elapsed >= 0.13 {
                if p.side == Side::Player {
                    view.player_state.shield = 0;
                } else {
                    view.enemy_state.shield = 0;
                }
            }
            return view;
        }
        let mut view = p.after.clone();
        if self.elapsed < CONTACT + SECOND
            && let Some(hit) = p.result.hits.get(1)
        {
            if p.side == Side::Player {
                view.resolve += hit.damage;
                view.enemy_state.shield += hit.blocked;
            } else {
                view.patience += hit.damage;
                view.player_state.shield += hit.blocked;
            }
        }
        view
    }
}

#[derive(Default, Resource)]
pub(crate) struct Motion {
    clips: VecDeque<Clip>,
    pub sounds: Vec<crate::battle_sound::Cue>,
    pub plan: Vec<String>,
    pub opening: Option<Fight>,
    pub completed: usize,
    pub max_enemy: i32,
}

impl Motion {
    pub fn remember(&mut self, fight: &Fight, plan: &[String], max_enemy: i32) {
        self.max_enemy = max_enemy;
        if self.plan != plan {
            self.plan = plan.to_owned();
        }
        if self.opening.as_ref() != Some(fight) {
            self.opening = Some(fight.clone());
        }
        self.completed = 0;
    }
    pub fn push(&mut self, name: String, play: PlayedCard) {
        if play.side == Side::Enemy
            && self.completed == 0
            && !self.clips.iter().any(|clip| clip.play.side == Side::Enemy)
        {
            self.opening = Some(play.before.clone());
        }
        self.clips.push_back(Clip {
            name,
            play,
            elapsed: 0.,
        });
    }
    pub fn busy(&self) -> bool {
        !self.clips.is_empty()
    }
    pub fn active(&self) -> Option<&Clip> {
        self.clips.front()
    }
    pub fn advance(&mut self, dt: f32, impacts: &mut MessageWriter<BattleImpact>) {
        let Some(clip) = self.clips.front_mut() else {
            return;
        };
        let old = clip.elapsed;
        clip.elapsed += dt;
        crate::battle_sound::collect(clip, old, &mut self.sounds);
        let p = &clip.play;
        let target = if p.side == Side::Player {
            Combatant::Opponent
        } else {
            Combatant::Player
        };
        for (i, hit) in p.result.hits.iter().enumerate() {
            let at = CONTACT + i as f32 * SECOND;
            if old < at && clip.elapsed >= at {
                if hit.blocked == 0 && hit.damage == 0 {
                    impacts.write(BattleImpact {
                        target,
                        amount: 0,
                        label: "⊘".into(),
                        harmful: false,
                    });
                }
                if hit.blocked > 0 {
                    impacts.write(BattleImpact {
                        target,
                        amount: -hit.blocked,
                        label: "▤".into(),
                        harmful: false,
                    });
                }
                if hit.damage > 0 {
                    impacts.write(BattleImpact {
                        target,
                        amount: -hit.damage,
                        label: String::new(),
                        harmful: true,
                    });
                }
            }
        }
        if clip.elapsed >= clip.duration() {
            if p.side == Side::Enemy {
                self.completed += 1;
            }
            self.clips.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_battle::{Card, CardKind};
    #[test]
    fn finishers_follow_the_damage_that_gets_through() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        let try_move = |kind, combo, temporary, shield, block| {
            let mut f = fight.clone();
            f.player_state.combo = combo;
            f.player_state.temporary = temporary;
            f.player_state.shield = shield;
            f.enemy_state.shield = block;
            Clip {
                name: String::new(),
                play: f
                    .play_recorded(Side::Player, Card { kind, power: 1 })
                    .unwrap(),
                elapsed: 0.,
            }
        };
        use CardKind::{CashIn, DoubleStrike};
        assert_eq!(
            try_move(CashIn, 3, 0, 3, 0).finisher(),
            Some("battle-finisher-tax")
        );
        assert_eq!(
            try_move(DoubleStrike, 0, 1, 0, 0).finisher(),
            Some("battle-finisher-coffee")
        );
        assert_eq!(try_move(DoubleStrike, 2, 0, 0, 0).finisher(), None);
        let partly_blocked = try_move(DoubleStrike, 3, 0, 0, 4);
        assert_eq!(partly_blocked.finisher(), Some("battle-finisher-paperwork"));
        assert_eq!(partly_blocked.first_damage_index(), Some(1));
        let blocked = try_move(DoubleStrike, 3, 0, 0, 5);
        assert_eq!(blocked.finisher(), None);
        assert_eq!(blocked.first_damage_index(), None);
    }

    #[test]
    fn shield_and_damage_tick_at_their_own_contacts() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        f.prepare_round(&mut rng);
        f.player_state.combo = 3;
        f.enemy_state.shield = 3;
        let play = f
            .play_recorded(
                Side::Player,
                Card {
                    kind: CardKind::DoubleStrike,
                    power: 1,
                },
            )
            .unwrap();
        let mut clip = Clip {
            name: String::new(),
            play,
            elapsed: 0.,
        };
        let before = clip.frame();
        assert_eq!(
            (
                before.resolve,
                before.enemy_state.shield,
                before.player_state.combo
            ),
            (20, 3, 3)
        );
        clip.elapsed = CONTACT;
        let first = clip.frame();
        assert_eq!(
            (
                first.resolve,
                first.enemy_state.shield,
                first.player_state.combo
            ),
            (19, 0, 0)
        );
        clip.elapsed = CONTACT + SECOND;
        assert_eq!(clip.frame().resolve, 18);
    }
}
