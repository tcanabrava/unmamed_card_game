//! Game rules for symmetric battles with Attack, Defense, PowerTrip, and
//! WebSearch cards. Both sides use D4 turn allowances.
//!
//! The host owns card identities, draw piles, hands, opponent decisions, and
//! rewards. The [`Fight`] tracks composure (`resolve` for the opponent and
//! `patience` for the player), shields, modifiers, and allowances.
//!
//! # Run a round
//!
//! 1. Start a fight with a nonempty enemy deck and call [`Fight::prepare_round`].
//! 2. Call [`Fight::roll_player`], validate card ownership in the host, and pass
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fight {
    pub enemy: String,
    pub resolve: i32,
    pub patience: i32,
    pub player_state: Modifiers,
    pub enemy_state: Modifiers,
    pub cards_left: u32,
    pub enemy_cards_left: u32,
    pub rolled: bool,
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
            enemy: enemy.into(),
            resolve,
            patience,
            deck,
            player_state: Modifiers::default(),
            enemy_state: Modifiers::default(),
            cards_left: 0,
            enemy_cards_left: 0,
            rolled: false,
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
    Defense,
    PowerTrip,
    WebSearch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub kind: CardKind,
    pub power: i32,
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Modifiers {
    pub shield: i32,
    pub power: i32,
    /// Attack power gained at the beginning of every subsequent round.
    pub growth: i32,
    /// Extra attack power, expiring at the end of this side's turn.
    pub temporary: i32,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolution {
    pub damage: i32,
    pub blocked: i32,
    pub shield: i32,
    pub growth: i32,
    pub temporary: i32,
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
        if self.rolled {
            return Err("You have already rolled this turn");
        }
        let roll = rng.die(4);
        self.cards_left = roll;
        self.rolled = true;
        Ok(roll)
    }
    pub fn prepare_round(&mut self, rng: &mut Rng) {
        self.round += 1;
        self.rolled = false;
        self.cards_left = 0;
        self.enemy_cards_left = rng.die(4);
        self.player_state.shield = 0;
        for state in [&mut self.player_state, &mut self.enemy_state] {
            state.temporary = 0;
            state.power = state.power.saturating_add(state.growth);
        }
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
            return Err("Roll your D4 before playing, or end your turn");
        }
        *remaining -= 1;
        let mut result = Resolution::default();
        match card.kind {
            CardKind::Attack => {
                let amount = card
                    .power
                    .saturating_add(source.power)
                    .saturating_add(source.temporary);
                result.blocked = amount.min(target.shield);
                target.shield -= result.blocked;
                result.damage = (amount - result.blocked).min((*health).max(0));
                *health -= result.damage;
            }
            CardKind::Defense => {
                source.shield = source.shield.saturating_add(card.power);
                result.shield = card.power;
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
        Ok(result)
    }
    /// Enemy shields expire immediately before its response, after protecting it from the player.
    pub fn begin_enemy_turn(&mut self) {
        self.enemy_state.shield = 0;
        self.player_state.temporary = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fight() -> Fight {
        let mut f = Fight::start("opponent", 30, 30, vec!["card".into()], &mut Rng::new(1));
        f.prepare_round(&mut Rng::new(2));
        f.cards_left = 4;
        f.rolled = true;
        f.enemy_cards_left = 4;
        f
    }
    fn card(kind: CardKind, power: i32) -> Card {
        Card { kind, power }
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
            f.rolled = false;
            f.cards_left = 0;
            assert!(f.play(Side::Player, card(CardKind::Defense, 1)).is_err());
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
        f.roll_player(&mut Rng::new(5)).unwrap();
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
