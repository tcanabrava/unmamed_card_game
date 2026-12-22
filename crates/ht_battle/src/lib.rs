//! Turn-based composure battles. Guards and debuffs set up the next strike.
//!
//! The host owns card identities, draw piles, hands, opponent decisions, and
//! rewards. The [`Fight`] tracks composure (`resolve` for the opponent and
//! `patience` for the player), shields, modifiers, and allowances.
//!
//! # Run a round
//!
//! 1. Start a fight with a nonempty enemy deck and call [`Fight::prepare_round`].
//! 2. Optionally call [`Fight::roll_player`], validate card ownership in the host, and pass
//!    the chosen card effect to [`Fight::play`]. Use the [`Resolution`] to
//!    present damage, blocks, and modifiers.
//! 3. On pass, call [`Fight::begin_enemy_turn`] and apply the enemy's cards.
//!    Check [`Fight::standing`] after plays and prepare another round if the
//!    fight is still active.
//!
//! ```rust
//! use ht_battle::{Card, CardKind, Fight, Side};
//! use ht_dice::Rng;
//!
//! fn main() -> Result<(), &'static str> {
//!     let mut rng = Rng::new(1867);
//!     let mut fight = Fight::start("opponent", 12, 10, vec!["reply".into()], &mut rng);
//!     fight.prepare_round(&mut rng);
//!     let allowance = fight.roll_player(&mut rng)?;
//!     let result = fight.play(Side::Player, Card { kind: CardKind::Attack, power: 2 })?;
//!     println!("D4 allowance: {allowance}, damage: {}", result.damage);
//!     // On pass, call begin_enemy_turn(), apply Side::Enemy cards, then prepare
//!     // the next round if standing() is still Standing::Continues.
//!     Ok(())
//! }
//! ```

use ht_dice::Rng;
use serde::{Deserialize, Serialize};

/// How a fight stands after an exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Standing {
    /// The enemy's resolve is gone.
    Won,
    /// Player composure reached zero.
    Lost,
    /// Both sides still have composure.
    Continues,
}

/// Enemy perks modify the same resolution used for forecasts and playback.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Passive {
    #[default]
    None,
    Tenure,
    RedTape,
    Deposit,
    Overtime,
    Surcharge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    #[serde(default)]
    pub passive: Passive,
    pub enemy: String,
    pub resolve: i32,
    pub patience: i32,
    pub player_state: Modifiers,
    pub enemy_state: Modifiers,
    pub cards_left: u32,
    pub enemy_cards_left: u32,
    pub opening_locked: bool,
    pub round: u32,
    deck: Vec<String>,
}

impl Fight {
    /// Registers an enemy deck and initial composure totals.
    /// Panics if the deck is empty.
    pub fn start(
        enemy: impl Into<String>,
        resolve: i32,
        patience: i32,
        mut deck: Vec<String>,
        rng: &mut Rng,
    ) -> Self {
        assert!(!deck.is_empty(), "an enemy needs at least one intent");
        rng.shuffle(&mut deck);
        Fight {
            passive: Passive::None,
            enemy: enemy.into(),
            resolve,
            patience,
            deck,
            player_state: Modifiers::default(),
            enemy_state: Modifiers::default(),
            cards_left: 0,
            enemy_cards_left: 0,
            opening_locked: false,
            round: 0,
        }
    }

    /// The registered enemy deck, used by hosts to validate card ownership.
    pub fn deck(&self) -> &[String] {
        &self.deck
    }
}

/// Discourse cards use the same rules on either side of a fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    Attack,
    CashIn,
    DoubleStrike,
    Defense,
    PowerTrip,
    WebSearch,
    Expose,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub kind: CardKind,
    pub power: i32,
}
impl CardKind {
    pub fn is_attack(self) -> bool {
        matches!(self, Self::Attack | Self::CashIn | Self::DoubleStrike)
    }
}
impl Default for Card {
    fn default() -> Self {
        Self {
            kind: CardKind::Attack,
            power: 1,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Player,
    Enemy,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modifiers {
    pub shield: i32,
    pub power: i32,
    /// Attack power gained at the beginning of every subsequent round.
    pub growth: i32,
    /// Extra attack power, expiring at the end of this side's turn.
    pub temporary: i32,
    /// Guard and Expose bank damage for one attack this turn.
    pub combo: i32,
    /// Reduction applied to the next attack, even in a later round.
    pub weak: i32,
}
/// One contact, capped by the shield and health remaining at that instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub damage: i32,
    pub blocked: i32,
}

/// Optional presentation record. Forecasting and simulations use play directly.
#[derive(Debug, Clone)]
pub struct PlayedCard {
    pub side: Side,
    pub card: Card,
    pub before: Fight,
    pub after: Fight,
    pub result: Resolution,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolution {
    /// Perk applied by this card, including a conditional Surcharge.
    pub triggered: Passive,
    /// Bonus banked for a later strike by this card alone.
    pub combo_gained: i32,
    pub hits: Vec<Hit>,
    pub shield_spent: i32,
    pub damage: i32,
    pub blocked: i32,
    pub shield: i32,
    pub growth: i32,
    pub temporary: i32,
    pub weakened: i32,
}
impl Fight {
    pub fn standing(&self) -> Standing {
        if self.resolve <= 0 {
            Standing::Won
        } else if self.patience <= 0 {
            Standing::Lost
        } else {
            Standing::Continues
        }
    }
    pub fn roll_player(&mut self, rng: &mut Rng) -> Result<u32, &'static str> {
        if self.round != 1 || self.opening_locked || self.cards_left != 3 {
            return Err("Only before your first card can you risk the opening three actions");
        }
        let roll = rng.die(4);
        self.cards_left = roll;
        self.opening_locked = true;
        Ok(roll)
    }
    pub fn prepare_round(&mut self, rng: &mut Rng) {
        self.round += 1;
        self.opening_locked = self.round != 1;
        self.cards_left = 3;
        self.enemy_cards_left = rng.die(4);
        self.player_state.shield = 0;
        for state in [&mut self.player_state, &mut self.enemy_state] {
            state.temporary = 0;
            state.combo = 0;
            state.power = state.power.saturating_add(state.growth);
        }
    }
    /// Simulate the visible plan without drawing cards or advancing the RNG.
    /// The forecast includes shield, combo bonuses, weakness and lethal hits.
    pub fn incoming_damage(&self, plan: impl IntoIterator<Item = Card>) -> i32 {
        self.forecast(plan).map(|result| result.damage).sum()
    }
    pub fn forecast(
        &self,
        plan: impl IntoIterator<Item = Card>,
    ) -> impl Iterator<Item = Resolution> {
        let mut preview = self.clone();
        preview.begin_enemy_turn();
        plan.into_iter()
            .map_while(move |card| preview.play(Side::Enemy, card).ok())
    }

    pub fn play_recorded(&mut self, side: Side, card: Card) -> Result<PlayedCard, &'static str> {
        let before = self.clone();
        let result = self.play(side, card)?;
        Ok(PlayedCard {
            side,
            card,
            before,
            after: self.clone(),
            result,
        })
    }

    pub fn play(&mut self, side: Side, card: Card) -> Result<Resolution, &'static str> {
        if self.standing() != Standing::Continues {
            return Err("The battle has ended");
        }
        if card.power <= 0 || card.power > 20 {
            return Err("Card power must be between 1 and 20");
        }
        let (remaining, source, target, health) = match side {
            Side::Player => (
                &mut self.cards_left,
                &mut self.player_state,
                &mut self.enemy_state,
                &mut self.resolve,
            ),
            Side::Enemy => (
                &mut self.enemy_cards_left,
                &mut self.enemy_state,
                &mut self.player_state,
                &mut self.patience,
            ),
        };
        if *remaining == 0 {
            return Err("No actions left. End your turn");
        }
        *remaining -= 1;
        if side == Side::Player {
            self.opening_locked = true;
        }
        let mut result = Resolution::default();
        if side == Side::Enemy {
            result.triggered = match (self.passive, card.kind) {
                (Passive::Tenure, CardKind::PowerTrip) | (Passive::RedTape, CardKind::Expose) => {
                    result.shield = 1;
                    self.passive
                }
                (Passive::Deposit, CardKind::Defense)
                | (Passive::Overtime, CardKind::WebSearch) => {
                    result.combo_gained = 1;
                    self.passive
                }
                (Passive::Surcharge, kind) if kind.is_attack() && target.weak > 0 => {
                    source.combo += 1;
                    self.passive
                }
                _ => Passive::None,
            };
        }
        match card.kind {
            CardKind::Attack | CardKind::CashIn | CardKind::DoubleStrike => {
                let amounts = source.attack_hits(card);
                if card.kind == CardKind::CashIn {
                    result.shield_spent = std::mem::take(&mut source.shield);
                }
                source.combo = 0;
                source.weak = 0;
                for amount in amounts.into_iter().flatten() {
                    let blocked = amount.min(target.shield);
                    target.shield -= blocked;
                    let damage = (amount - blocked).min(*health);
                    *health -= damage;
                    result.blocked += blocked;
                    result.damage += damage;
                    result.hits.push(Hit { damage, blocked });
                    if *health == 0 {
                        break;
                    }
                }
            }
            CardKind::Defense => {
                result.shield = card.power;
                result.combo_gained += 1;
            }
            CardKind::Expose => {
                result.combo_gained = 2;
                target.weak = target.weak.saturating_add(card.power);
                result.weakened = card.power;
            }
            CardKind::PowerTrip => {
                source.growth = source.growth.saturating_add(card.power);
                result.growth = card.power;
            }
            CardKind::WebSearch => {
                source.temporary = source.temporary.saturating_add(card.power);
                result.temporary = card.power;
            }
        }
        source.shield = source.shield.saturating_add(result.shield);
        source.combo += result.combo_gained;
        Ok(result)
    }
    /// Enemy shields expire immediately before its response, after protecting it from the player.
    pub fn begin_enemy_turn(&mut self) {
        self.enemy_state.shield = 0;
        self.player_state.temporary = 0;
        self.player_state.combo = 0;
        self.cards_left = 0;
        self.opening_locked = true;
    }
}

impl Modifiers {
    pub fn attack(&self, card: Card) -> i32 {
        self.attack_hits(card)
            .into_iter()
            .flatten()
            .fold(0, i32::saturating_add)
    }

    /// The second hit repeats persistent bonuses, never weakness or chain.
    pub fn attack_hits(&self, card: Card) -> [Option<i32>; 2] {
        let base = card
            .power
            .saturating_add(self.power)
            .saturating_add(self.temporary);
        let cash = if card.kind == CardKind::CashIn {
            self.shield
        } else {
            0
        };
        let first = base
            .saturating_add(self.combo)
            .saturating_add(cash)
            .saturating_sub(self.weak)
            .max(0);
        [
            Some(first),
            (card.kind == CardKind::DoubleStrike).then_some(base),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fight() -> Fight {
        let mut f = Fight::start("opponent", 30, 30, vec!["card".into()], &mut Rng::new(1));
        f.prepare_round(&mut Rng::new(2));
        f.cards_left = 4;
        f.opening_locked = true;
        f.enemy_cards_left = 4;
        f
    }
    fn card(kind: CardKind, power: i32) -> Card {
        Card { kind, power }
    }
    #[test]
    fn perks_apply_only_to_the_enemy_and_match_the_forecast() {
        use CardKind::*;
        for (passive, setup, shield, damage) in [
            (Passive::Tenure, PowerTrip, 1, 2),
            (Passive::RedTape, Expose, 1, 4),
            (Passive::Deposit, Defense, 1, 4),
            (Passive::Overtime, WebSearch, 0, 4),
            (Passive::Surcharge, Expose, 0, 5),
        ] {
            let mut f = fight();
            let mut plain = f.clone();
            f.passive = passive;
            let plan = [card(setup, 1), card(Attack, 2)];
            for action in plan {
                assert_eq!(
                    f.play(Side::Player, action),
                    plain.play(Side::Player, action)
                );
            }
            assert_eq!(f.player_state, plain.player_state);
            let mut f = fight();
            f.passive = passive;
            let preview = f.forecast(plan).collect::<Vec<_>>();
            assert_eq!((preview[0].shield, preview[1].damage), (shield, damage));
            let trigger = usize::from(passive == Passive::Surcharge);
            assert_eq!(preview[trigger].triggered, passive);
            assert_eq!(preview[1 - trigger].triggered, Passive::None);
            if passive == Passive::Deposit {
                assert_eq!(preview[0].combo_gained, 2);
            }
            f.begin_enemy_turn();
            for (action, expected) in plan.into_iter().zip(preview) {
                assert_eq!(f.play(Side::Enemy, action).unwrap(), expected);
            }
            assert_eq!(f.enemy_state.shield, shield);
            assert_eq!(f.enemy_state.combo, 0);
        }
    }

    #[test]
    fn defense_absorbs_damage_identically_for_both_sides() {
        for (defender, attacker) in [(Side::Player, Side::Enemy), (Side::Enemy, Side::Player)] {
            let mut f = fight();
            f.play(defender, card(CardKind::Defense, 3)).unwrap();
            let hit = f.play(attacker, card(CardKind::Attack, 5)).unwrap();
            assert_eq!((hit.damage, hit.blocked), (2, 3));
            assert_eq!(
                if defender == Side::Player {
                    f.patience
                } else {
                    f.resolve
                },
                28
            );
        }
    }
    #[test]
    fn search_expires_and_power_trip_grows_each_round_for_both_sides() {
        let mut f = fight();
        for side in [Side::Player, Side::Enemy] {
            f.play(side, card(CardKind::PowerTrip, 1)).unwrap();
            f.play(side, card(CardKind::WebSearch, 2)).unwrap();
            assert_eq!(f.play(side, card(CardKind::Attack, 3)).unwrap().damage, 5);
        }
        f.prepare_round(&mut Rng::new(4));
        for state in [&f.player_state, &f.enemy_state] {
            assert_eq!((state.power, state.growth, state.temporary), (1, 1, 0));
        }
        f.prepare_round(&mut Rng::new(5));
        assert_eq!(f.player_state.power, 2);
        assert_eq!(f.enemy_state.power, 2);
    }
    #[test]
    fn d4_limits_cards_and_cannot_be_rerolled() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..50 {
            let mut f = fight();
            f.opening_locked = false;
            f.cards_left = 3;
            let allowance = f.roll_player(&mut Rng::new(seed)).unwrap();
            seen.insert(allowance);
            assert!(f.roll_player(&mut Rng::new(seed + 1)).is_err());
            for _ in 0..allowance {
                f.play(Side::Player, card(CardKind::Defense, 1)).unwrap();
            }
            assert!(f.play(Side::Player, card(CardKind::Defense, 1)).is_err());
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![1, 2, 3, 4]);
    }
    #[test]
    fn defense_survives_the_opposing_turn_and_then_expires() {
        let mut f = fight();
        f.play(Side::Player, card(CardKind::Defense, 5)).unwrap();
        f.begin_enemy_turn();
        assert_eq!(
            f.play(Side::Enemy, card(CardKind::Attack, 3))
                .unwrap()
                .damage,
            0
        );
        f.play(Side::Enemy, card(CardKind::Defense, 4)).unwrap();
        f.prepare_round(&mut Rng::new(3));
        assert_eq!(f.player_state.shield, 0);
        assert_eq!(f.enemy_state.shield, 4);
        assert!(f.roll_player(&mut Rng::new(5)).is_err());
        assert_eq!(
            f.play(Side::Player, card(CardKind::Attack, 3))
                .unwrap()
                .damage,
            0
        );
        f.begin_enemy_turn();
        assert_eq!(f.enemy_state.shield, 0);
    }
    #[test]
    fn guard_expose_and_strike_consume_bonuses_once() {
        let mut f = fight();
        f.play(Side::Player, card(CardKind::Defense, 1)).unwrap();
        f.play(Side::Player, card(CardKind::Expose, 2)).unwrap();
        assert_eq!(
            f.play(Side::Player, card(CardKind::Attack, 2))
                .unwrap()
                .damage,
            5
        );
        assert_eq!(
            f.play(Side::Player, card(CardKind::Attack, 2))
                .unwrap()
                .damage,
            2
        );
        f.begin_enemy_turn();
        assert_eq!(
            f.play(Side::Enemy, card(CardKind::Attack, 4))
                .unwrap()
                .damage,
            1
        );
        assert_eq!(
            f.play(Side::Enemy, card(CardKind::Attack, 4))
                .unwrap()
                .damage,
            4
        );
    }
    #[test]
    fn cash_in_spends_guard_and_double_strike_repeats_rush_only() {
        let mut f = fight();
        f.play(Side::Player, card(CardKind::Defense, 3)).unwrap();
        let cash = card(CardKind::CashIn, 1);
        assert_eq!(f.player_state.attack(cash), 5);
        assert_eq!(f.play(Side::Player, cash).unwrap().damage, 5);
        assert_eq!(f.player_state.shield, 0);
        f.play(Side::Player, card(CardKind::WebSearch, 2)).unwrap();
        f.player_state.combo = 1;
        f.player_state.weak = 2;
        let double = card(CardKind::DoubleStrike, 1);
        assert_eq!(f.play(Side::Player, double).unwrap().damage, 5);
    }
    #[test]
    fn forecast_includes_enemy_combos_without_spending_them() {
        let mut f = fight();
        f.player_state.shield = 1;
        f.enemy_state.weak = 2;
        let plan = [
            card(CardKind::Defense, 3),
            card(CardKind::Expose, 1),
            card(CardKind::CashIn, 2),
        ];
        assert_eq!(f.incoming_damage(plan), 5);
        assert_eq!(f.enemy_state.weak, 2);
        assert_eq!(f.patience, 30);
        f.begin_enemy_turn();
        for c in plan {
            f.play(Side::Enemy, c).unwrap();
        }
        assert_eq!(f.patience, 25);
        assert_eq!(f.player_state.weak, 1);
    }
    #[test]
    fn double_preserves_contacts_and_stops_on_lethal() {
        let mut f = fight();
        f.player_state.combo = 3;
        f.enemy_state.shield = 4;
        let double = card(CardKind::DoubleStrike, 1);
        let play = f.play_recorded(Side::Player, double).unwrap();
        assert_eq!(
            play.result.hits,
            [
                Hit {
                    blocked: 4,
                    damage: 0
                },
                Hit {
                    blocked: 0,
                    damage: 1
                },
            ]
        );
        assert_eq!(play.before.player_state.combo, 3);
        assert_eq!(play.after.player_state.combo, 0);
        f.resolve = 1;
        assert_eq!(f.play(Side::Player, double).unwrap().hits.len(), 1);
    }

    #[test]
    fn lethal_damage_is_clamped_and_ends_play() {
        let mut f = fight();
        f.resolve = 1;
        assert_eq!(
            f.play(Side::Player, card(CardKind::Attack, 5))
                .unwrap()
                .damage,
            1
        );
        assert_eq!(f.standing(), Standing::Won);
        assert!(f.play(Side::Enemy, card(CardKind::Attack, 1)).is_err());
    }
}
