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
//!     let result = fight.play(Side::Player, Card::new(CardKind::Attack, 2))?;
//!     println!("D4 allowance: {allowance}, damage: {}", result.damage);
//!     // On pass, call begin_enemy_turn(), apply Side::Enemy cards, then prepare
//!     // the next round if standing() is still Standing::Continues.
//!     Ok(())
//! }
//! ```

use ht_dice::Rng;
use serde::{Deserialize, Serialize};

mod pair;
pub use pair::{Partner, Trick};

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
    Impound,
    BrokenPromise,
    CreditTheft,
    Hangover,
    Silence,
    TouristPrice,
    Review,
    Viva,
    /// Second phases. The student's Guards give half their shield.
    Foreclosure,
    /// A kind of card already played this turn does nothing.
    NotListening,
    /// Two actions a round.
    FiveMinutes,
    SoundBite,
    SpareChange,
    RepeatCustomer,
    LightFingers,
    MatchedGiving,
    FinePrint,
}

/// A boss changes its rule once, at half health.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecondWind {
    pub passive: Passive,
    pub heal: i32,
}

/// Chapter effects are part of the fight so a preview, a replay and a
/// restored game all resolve the same announced cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pressure {
    pub minimum_reply: u32,
    pub adaptive: bool,
    pub opening_guard: i32,
    pub cold_every: u32,
    pub deadline: i32,
    pub inherit_guard: bool,
    pub viva_growth: i32,
}

impl Default for Pressure {
    fn default() -> Self {
        Self {
            minimum_reply: 1,
            adaptive: false,
            opening_guard: 0,
            cold_every: 0,
            deadline: 0,
            inherit_guard: false,
            viva_growth: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    #[serde(default)]
    pub pressure: Pressure,
    #[serde(default)]
    pub passive: Passive,
    /// Still to come. Taken when it starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<SecondWind>,
    pub enemy: String,
    pub resolve: i32,
    #[serde(default)]
    pub initial_resolve: i32,
    pub patience: i32,
    pub player_state: Modifiers,
    pub enemy_state: Modifiers,
    pub cards_left: u32,
    pub enemy_cards_left: u32,
    pub opening_locked: bool,
    pub round: u32,
    deck: Vec<String>,
    /// A second opponent. See [`Fight::aim`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner: Option<Box<Partner>>,
    /// What this opponent does for the partner.
    #[serde(default, skip_serializing_if = "alone")]
    pub trick: Trick,
    /// Attack power the survivor of a pair gains.
    #[serde(default, skip_serializing_if = "calm")]
    pub anger: i32,
    /// The announced reply. Hosts only need to fill it in for a pair.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plan: Vec<Card>,
}

fn alone(trick: &Trick) -> bool {
    *trick == Trick::None
}

fn calm(anger: &i32) -> bool {
    *anger == 0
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
            second: None,
            pressure: Pressure::default(),
            enemy: enemy.into(),
            resolve,
            initial_resolve: resolve,
            patience,
            deck,
            player_state: Modifiers::default(),
            enemy_state: Modifiers::default(),
            cards_left: 0,
            enemy_cards_left: 0,
            opening_locked: false,
            round: 0,
            partner: None,
            trick: Trick::None,
            anger: 0,
            plan: Vec::new(),
        }
    }

    /// The registered enemy deck, used by hosts to validate card ownership.
    pub fn deck(&self) -> &[String] {
        &self.deck
    }

    /// A second phase brings its own cards. The host deals from them.
    /// Panics if the deck is empty.
    pub fn replace_deck(&mut self, deck: Vec<String>) {
        assert!(!deck.is_empty(), "an enemy needs at least one intent");
        self.deck = deck;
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
    #[serde(default)]
    pub twist: Twist,
}

/// A secondary rule on a card. Unlike an opponent's passive, it follows
/// the card when it is drafted, upgraded or moved between decks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Twist {
    #[default]
    None,
    File,
    Appeal,
    Espresso,
    Recover,
    Credit,
    Plagiarise,
    Recruit,
    Rally,
}

impl Card {
    pub const fn new(kind: CardKind, power: i32) -> Self {
        Self {
            kind,
            power,
            twist: Twist::None,
        }
    }

    pub fn valid_twist(self) -> bool {
        match self.twist {
            Twist::None | Twist::Plagiarise | Twist::Recover => true,
            Twist::Appeal | Twist::Rally => self.kind.is_attack(),
            Twist::Recruit | Twist::File => !self.kind.is_attack(),
            Twist::Espresso => self.kind == CardKind::WebSearch,
            Twist::Credit => self.kind == CardKind::Defense,
        }
    }

    pub fn guard(self) -> i32 {
        self.power + if self.twist == Twist::Credit { 2 } else { 0 }
    }
}
impl CardKind {
    pub fn is_attack(self) -> bool {
        matches!(self, Self::Attack | Self::CashIn | Self::DoubleStrike)
    }
}
impl Default for Card {
    fn default() -> Self {
        Self::new(CardKind::Attack, 1)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Player,
    Enemy,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Modifiers {
    pub files: i32,
    pub allies: i32,
    /// Weakness due at the start of the next round.
    pub debt: i32,
    /// Captured before the shield and Rush expire, spent on the first reply.
    pub reply_bonus: i32,
    pub caffeinated: bool,
    /// Count cards, not contacts. A double strike is one attack.
    #[serde(alias = "attacked", deserialize_with = "attack_count")]
    pub attack_cards: u32,
    pub last_was_recover: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub last_was_attack: bool,
    /// One bit per kind of card played this round.
    pub kinds: u8,
    pub actions_used: u32,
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

// Older campaign saves only knew whether an attack had been made.
fn attack_count<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Count {
        Legacy(bool),
        Cards(u32),
    }
    Ok(match Count::deserialize(d)? {
        Count::Legacy(attacked) => u32::from(attacked),
        Count::Cards(n) => n,
    })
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
    pub stolen: i32,
    pub bonus_damage: i32,
    /// Already included in the attack. Show the cause on the enemy card.
    pub reply_bonus: i32,
    pub self_weak: i32,
    pub phase_shield: i32,
    /// This hit started the opponent's second phase.
    pub new_phase: bool,
    pub healed: i32,
    /// The opponent has already heard this one.
    pub ignored: bool,
}
impl Fight {
    pub fn standing(&self) -> Standing {
        if self.resolve <= 0 && self.partner.is_none() {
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
    /// The host owns the hand. A held card stays in slot zero until released.
    pub fn locked_slots(&self) -> usize {
        usize::from(self.watched_by(Passive::Impound) && self.round.is_multiple_of(2))
    }

    pub fn next_actions(&self) -> u32 {
        if self.passive == Passive::FiveMinutes {
            return 2;
        }
        if self.watched_by(Passive::Overtime)
            && self.player_state.actions_used >= 3
            && !self.player_state.last_was_recover
        {
            2
        } else {
            3
        }
    }

    pub fn required_attacks(&self) -> u32 {
        match self.round {
            0 | 1 => 0,
            2 | 3 => 1,
            _ => 2,
        }
    }

    pub fn rent_increase(&self) -> i32 {
        (self.round.saturating_sub(1) / 2).min(2) as i32
    }

    pub fn deadline_bonus(&self) -> i32 {
        self.pressure.deadline * self.cards_left as i32
    }

    /// Snapshot the student's choices before shields and Rush expire. The
    /// opponent's own setup cards cannot change this part of the first hit.
    pub fn first_hit_bonus(&self) -> i32 {
        let player = &self.player_state;
        match self.passive {
            Passive::Tenure if player.attack_cards < self.required_attacks() => 2,
            Passive::Impound if player.attack_cards >= 2 => 2,
            Passive::Deposit => (self.rent_increase() - player.files).max(0),
            Passive::BrokenPromise => self.enemy_state.shield.min(3),
            Passive::CreditTheft => player.temporary,
            Passive::TouristPrice if player.shield == 0 => 1,
            Passive::SoundBite if player.last_was_attack => 2,
            Passive::SpareChange if self.cards_left > 0 => 1,
            Passive::RepeatCustomer if player.actions_used > player.kinds.count_ones() => 2,
            Passive::FinePrint => player.combo.min(2),
            _ => 0,
        }
    }

    pub fn prepare_round(&mut self, rng: &mut Rng) {
        self.round += 1;
        self.opening_locked = self.round != 1;
        self.cards_left = self.next_actions();
        self.roll_replies(rng);
        if self.round == 1 {
            self.enemy_state.shield += self.pressure.opening_guard;
            if let Some(other) = &mut self.partner {
                other.state.shield += self.pressure.opening_guard;
            }
        }
        if self.pressure.cold_every > 0 && self.round.is_multiple_of(self.pressure.cold_every) {
            self.player_state.weak += 1;
        }
        self.player_state.shield = self.player_state.allies;
        let other = self.partner.as_mut().map(|p| &mut p.state);
        for state in [&mut self.player_state, &mut self.enemy_state].into_iter().chain(other) {
            state.weak = state.weak.saturating_add(std::mem::take(&mut state.debt));
            state.reply_bonus = 0;
            state.attack_cards = 0;
            state.last_was_recover = false;
            state.last_was_attack = false;
            state.kinds = 0;
            state.actions_used = 0;
            state.caffeinated = false;
            state.temporary = 0;
            state.combo = 0;
            state.power = state.power.saturating_add(state.growth);
        }
        self.play_tricks();
    }
    /// Simulate the visible plan without drawing cards or advancing the RNG.
    /// The forecast includes shield, combo bonuses, weakness and lethal hits,
    /// and the partner's announced cards after `plan`.
    pub fn incoming_damage(&self, plan: impl IntoIterator<Item = Card>) -> i32 {
        if self.partner.is_none() {
            return self.forecast(plan).map(|result| result.damage).sum();
        }
        let (first, second) = self.replies(plan);
        first.iter().chain(&second).map(|result| result.damage).sum()
    }
    pub fn forecast(
        &self,
        plan: impl IntoIterator<Item = Card>,
    ) -> impl Iterator<Item = Resolution> {
        let mut preview = self.clone();
        // Whoever is down keeps no promises.
        let standing = self.resolve > 0;
        preview.begin_enemy_turn();
        plan.into_iter()
            .take_while(move |_| standing)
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
        if !card.valid_twist() {
            return Err("Invalid twist for this move");
        }
        self.promote();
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
        source.actions_used += 1;
        source.last_was_recover = card.twist == Twist::Recover;
        source.last_was_attack = card.kind.is_attack();
        if side == Side::Player {
            self.opening_locked = true;
        }
        let mut result = Resolution::default();
        let bit = 1 << card.kind as u8;
        let repeated = source.kinds & bit != 0;
        source.kinds |= bit;
        if side == Side::Player && self.passive == Passive::NotListening && repeated {
            // Not even its Recover counts as having been said.
            source.last_was_recover = false;
            result.triggered = self.passive;
            result.ignored = true;
            return Ok(result);
        }
        source.apply_twist(card.twist, target, &mut result);
        if side == Side::Enemy {
            self.passive.apply(card.kind, source, target, &mut result);
        }
        match card.kind {
            CardKind::Attack | CardKind::CashIn | CardKind::DoubleStrike => {
                let amounts = source.attack_hits(card);
                source.attack_cards += 1;
                result.bonus_damage = source.twist_bonus(card);
                if card.twist == Twist::Appeal {
                    source.files = 0;
                }
                if source.caffeinated {
                    result.combo_gained += 1;
                }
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
                if side == Side::Enemy && self.passive == Passive::Hangover && result.blocked > 0 {
                    result.triggered = self.passive;
                    result.self_weak = 2;
                    source.weak += 2;
                }
                if side == Side::Player
                    && (self.passive == Passive::Review || self.second.is_some())
                    && *health > 0
                    && *health <= self.initial_resolve / 2
                {
                    result.triggered = self.passive;
                    result.new_phase = true;
                    if self.passive == Passive::Review {
                        self.passive = Passive::Viva;
                        target.growth += self.pressure.viva_growth;
                        if card.twist != Twist::Appeal || result.bonus_damage < 4 {
                            result.phase_shield = 3;
                            target.shield += result.phase_shield;
                        }
                    }
                    if let Some(second) = self.second.take() {
                        self.passive = second.passive;
                        result.healed = second.heal.min(self.initial_resolve - *health);
                        *health += result.healed;
                    }
                }
            }
            CardKind::Defense => {
                result.shield += card.guard();
                if side == Side::Player && self.passive == Passive::Foreclosure {
                    result.triggered = self.passive;
                    result.shield = (result.shield + 1) / 2;
                }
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
        self.promote();
        self.brace();
        if self.aim() {
            self.brace();
            self.aim();
        }
        self.read_notes();
        // Bank unused actions as Chain. They must not trigger the opponent's
        // own passive (e.g. Surcharge) or be paid again during playback.
        self.enemy_state.combo += self.deadline_bonus();
        self.player_state.temporary = 0;
        self.player_state.combo = 0;
        self.cards_left = 0;
        self.opening_locked = true;
    }

    fn brace(&mut self) {
        // Playback forecasts from the recorded start of the reply, where
        // the shield or Rush that funded this bonus has already expired.
        if self.enemy_state.reply_bonus == 0 && self.enemy_state.attack_cards == 0 {
            self.enemy_state.reply_bonus = self.first_hit_bonus();
        }
        // A shield can be inherited once, even when forecasting from playback.
        if self.pressure.inherit_guard && self.enemy_state.shield > 0 {
            self.enemy_state.power += 1;
        }
        self.enemy_state.shield = 0;
    }
}

impl Passive {
    fn apply(
        self,
        kind: CardKind,
        source: &mut Modifiers,
        target: &mut Modifiers,
        result: &mut Resolution,
    ) {
        result.triggered = match (self, kind) {
            (Passive::Tenure, CardKind::PowerTrip) | (Passive::RedTape, CardKind::Expose) => {
                result.shield = 1;
                self
            }
            (Passive::Deposit, CardKind::Defense) | (Passive::Overtime, CardKind::WebSearch) => {
                result.combo_gained = 1;
                self
            }
            (Passive::Silence, CardKind::Defense) => {
                target.weak += 1;
                result.weakened = 1;
                self
            }
            (Passive::LightFingers, CardKind::Expose) if target.shield > 0 => {
                target.shield -= 1;
                source.shield += 1;
                result.stolen += 1;
                self
            }
            (Passive::MatchedGiving, CardKind::Defense) if target.shield > 0 => {
                result.shield = target.shield.min(2);
                self
            }
            (_, kind) if kind.is_attack() => {
                let bonus = match self {
                    Passive::Surcharge if target.weak > 0 => 1,
                    Passive::Viva if source.weak == 0 => 1,
                    _ => {
                        result.reply_bonus = std::mem::take(&mut source.reply_bonus);
                        result.reply_bonus
                    }
                };
                source.combo += bonus;
                if bonus > 0 { self } else { Passive::None }
            }
            _ => Passive::None,
        };
    }
}

impl Modifiers {
    fn apply_twist(&mut self, twist: Twist, target: &mut Modifiers, result: &mut Resolution) {
        match twist {
            Twist::File => self.files = (self.files + 1).min(3),
            Twist::Recruit => self.allies = (self.allies + 1).min(2),
            Twist::Espresso => {
                self.caffeinated = true;
                self.debt += 1;
            }
            Twist::Credit => self.debt += 1,
            Twist::Recover => {
                self.weak = 0;
                self.debt = 0;
            }
            Twist::Plagiarise => {
                result.stolen = target.shield.min(2);
                target.shield -= result.stolen;
                self.shield += result.stolen;
            }
            Twist::None | Twist::Appeal | Twist::Rally => {}
        }
    }

    fn twist_bonus(&self, card: Card) -> i32 {
        match card.twist {
            Twist::Appeal => self.files * 2,
            Twist::Rally => self.allies,
            _ => 0,
        }
    }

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
            .saturating_add(self.twist_bonus(card))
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
        Card::new(kind, power)
    }
    #[test]
    fn a_second_wind_starts_once_at_half_health_and_heals_after_the_blow() {
        let mut f = fight();
        f.passive = Passive::Tenure;
        f.second = Some(SecondWind {
            passive: Passive::FiveMinutes,
            heal: 4,
        });
        let hit = f.play(Side::Player, card(CardKind::Attack, 14)).unwrap();
        assert!(!hit.new_phase);
        assert_eq!((f.resolve, f.passive), (16, Passive::Tenure));
        let hit = f.play(Side::Player, card(CardKind::Attack, 2)).unwrap();
        assert!(hit.new_phase);
        assert_eq!((hit.healed, f.resolve), (4, 18));
        assert_eq!((f.passive, f.second), (Passive::FiveMinutes, None));
        assert_eq!(f.next_actions(), 2);
        let hit = f.play(Side::Player, card(CardKind::Attack, 5)).unwrap();
        assert!(!hit.new_phase);
        // A finishing blow ends the fight instead.
        let mut f = fight();
        f.second = Some(SecondWind {
            passive: Passive::Viva,
            heal: 4,
        });
        f.resolve = 5;
        assert!(!f.play(Side::Player, card(CardKind::Attack, 9)).unwrap().new_phase);
        assert_eq!(f.standing(), Standing::Won);
    }

    #[test]
    fn second_phase_rules_halve_guards_and_ignore_repeats() {
        let mut f = fight();
        f.passive = Passive::Foreclosure;
        let guard = f.play(Side::Player, card(CardKind::Defense, 5)).unwrap();
        let full = card(CardKind::Defense, 5).guard();
        assert_eq!((guard.shield, f.player_state.shield), ((full + 1) / 2, (full + 1) / 2));
        let theirs = f.play(Side::Enemy, card(CardKind::Defense, 5)).unwrap();
        assert_eq!(theirs.shield, full);

        let mut f = fight();
        f.passive = Passive::NotListening;
        assert!(f.play(Side::Player, card(CardKind::Attack, 3)).unwrap().damage > 0);
        let again = f.play(Side::Player, card(CardKind::Attack, 3)).unwrap();
        assert!(again.ignored);
        assert_eq!((again.damage, f.resolve, f.cards_left), (0, 27, 2));
        assert!(!f.play(Side::Player, card(CardKind::Expose, 1)).unwrap().ignored);
        f.prepare_round(&mut Rng::new(3));
        assert!(!f.play(Side::Player, card(CardKind::Attack, 3)).unwrap().ignored);
    }

    #[test]
    fn cold_lands_every_third_round_and_recover_clears_it() {
        let mut f = fight();
        f.pressure.cold_every = 3;
        let mut rng = Rng::new(4);
        for round in 2..=6 {
            f.prepare_round(&mut rng);
            assert_eq!(f.player_state.weak, i32::from(round % 3 == 0));
            f.play(
                Side::Player,
                Card {
                    twist: Twist::Recover,
                    ..card(CardKind::Defense, 1)
                },
            )
            .unwrap();
            assert_eq!(f.player_state.weak, 0);
        }
    }

    #[test]
    fn deadlines_and_inheritance_match_preview_and_only_trigger_once() {
        let mut f = fight();
        f.pressure.deadline = 2;
        f.pressure.inherit_guard = true;
        f.enemy_state.shield = 2;
        f.cards_left = 2;
        f.passive = Passive::Surcharge;
        f.player_state.weak = 1;
        let attack = card(CardKind::Attack, 2);
        // Two attacks at 2 base + 1 inherited Power + 1 Surcharge, plus 4 once.
        assert_eq!(f.incoming_damage([attack; 2]), 12);
        let mut broken = f.clone();
        broken.play(Side::Player, attack).unwrap();
        assert_eq!(broken.enemy_state.shield, 1);
        broken.play(Side::Player, attack).unwrap();
        assert_eq!(broken.incoming_damage([attack; 2]), 4);
        f.begin_enemy_turn();
        assert_eq!(f.incoming_damage([attack; 2]), 12);
        assert_eq!(f.enemy_state.power, 1);
        assert_eq!(f.play(Side::Enemy, attack).unwrap().damage, 8);
        assert_eq!(f.play(Side::Enemy, attack).unwrap().damage, 4);
        f.prepare_round(&mut Rng::new(9));
        assert_eq!(f.enemy_state.power, 1);
    }

    #[test]
    fn autumn_review_gains_growth_once_at_half_health() {
        let mut f = fight();
        f.pressure.viva_growth = 1;
        f.passive = Passive::Review;
        f.play(Side::Player, card(CardKind::Attack, 15)).unwrap();
        assert_eq!(f.passive, Passive::Viva);
        f.play(Side::Player, card(CardKind::Attack, 1)).unwrap();
        assert_eq!(f.enemy_state.growth, 1);
        f.prepare_round(&mut Rng::new(5));
        assert_eq!(f.enemy_state.power, 1);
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
    fn twisted(kind: CardKind, power: i32, twist: Twist) -> Card {
        Card { kind, power, twist }
    }

    #[test]
    fn files_survive_rounds_and_pay_out_on_only_the_first_contact() {
        use CardKind::*;
        let mut f = fight();
        for _ in 0..4 {
            f.play(Side::Player, twisted(Defense, 2, Twist::File))
                .unwrap();
        }
        f.begin_enemy_turn();
        f.prepare_round(&mut Rng::new(1));
        assert_eq!(f.player_state.files, 3);
        let appeal = twisted(DoubleStrike, 1, Twist::Appeal);
        assert_eq!(f.player_state.attack_hits(appeal), [Some(7), Some(1)]);
        assert_eq!(f.play(Side::Player, appeal).unwrap().damage, 8);
        assert_eq!(f.play(Side::Player, appeal).unwrap().damage, 2);
    }

    #[test]
    fn rally_keeps_allies_and_their_shield_can_be_cashed_in() {
        use CardKind::*;
        let mut f = fight();
        for _ in 0..3 {
            f.play(Side::Player, twisted(Defense, 2, Twist::Recruit))
                .unwrap();
        }
        f.prepare_round(&mut Rng::new(1));
        let reply = f
            .play(Side::Player, twisted(CashIn, 2, Twist::Rally))
            .unwrap();
        assert_eq!((reply.shield_spent, reply.damage), (2, 6));
        assert_eq!(f.player_state.shield, 0);
        f.prepare_round(&mut Rng::new(1));
        assert_eq!(f.player_state.shield, 2);
    }

    #[test]
    fn recovery_cancels_the_crash_or_removes_it_after_it_lands() {
        use CardKind::*;
        let mut f = fight();
        let credit = twisted(Defense, 2, Twist::Credit);
        let recover = twisted(Expose, 2, Twist::Recover);
        assert_eq!(f.play(Side::Player, credit).unwrap().shield, 4);
        f.play(Side::Player, twisted(WebSearch, 2, Twist::Espresso))
            .unwrap();
        let hit = card(Attack, 2);
        assert_eq!(f.play(Side::Player, hit).unwrap().damage, 5);
        assert_eq!(f.play(Side::Player, hit).unwrap().damage, 5);
        f.prepare_round(&mut Rng::new(1));
        assert_eq!(f.player_state.weak, 2);
        assert!(!f.player_state.caffeinated);
        f.play(Side::Player, credit).unwrap();
        f.play(Side::Player, recover).unwrap();
        assert_eq!((f.player_state.debt, f.player_state.weak), (0, 0));
        f.prepare_round(&mut Rng::new(1));
        assert_eq!(f.play(Side::Player, hit).unwrap().damage, 2);
    }

    #[test]
    fn double_strikes_count_once_for_attendance_and_repeat_offences() {
        use CardKind::*;
        for (perk, expected) in [(Passive::Tenure, [2, 2, 0]), (Passive::Impound, [0, 0, 2])] {
            let mut f = fight();
            f.passive = perk;
            f.round = 4;
            for (count, bonus) in expected.into_iter().enumerate() {
                let plan = [card(Defense, 2), card(DoubleStrike, 2), card(Attack, 2)];
                let preview: Vec<_> = f.forecast(plan).collect();
                assert_eq!(f.player_state.attack_cards, count as u32);
                assert_eq!(preview[1].hits[0].damage, 3 + bonus);
                assert_eq!(preview[1].hits[1].damage, 2);
                assert_eq!(preview[2].damage, 2);
                let mut actual = f.clone();
                actual.begin_enemy_turn();
                for (action, predicted) in plan.into_iter().zip(preview) {
                    assert_eq!(actual.play(Side::Enemy, action).unwrap(), predicted);
                }
                f.play(Side::Player, card(DoubleStrike, 1)).unwrap();
            }
            f.prepare_round(&mut Rng::new(1));
            assert_eq!(f.player_state.attack_cards, 0);
        }
        let mut f = fight();
        f.passive = Passive::Tenure;
        for (round, need) in [(1, 0), (2, 1), (3, 1), (4, 2), (10, 2)] {
            f.round = round;
            assert_eq!(f.required_attacks(), need);
        }
    }

    #[test]
    fn holding_receipts_disputes_rent_but_appealing_spends_them() {
        use CardKind::*;
        let mut f = fight();
        f.passive = Passive::Deposit;
        let bill = [card(Attack, 4)];
        for (round, due) in [(1, 4), (2, 4), (3, 5), (4, 5), (5, 6)] {
            f.round = round;
            assert_eq!(f.incoming_damage(bill), due);
        }
        f.play(Side::Player, twisted(PowerTrip, 1, Twist::File))
            .unwrap();
        assert_eq!(f.incoming_damage(bill), 5);
        f.play(Side::Player, twisted(PowerTrip, 1, Twist::File))
            .unwrap();
        assert_eq!(f.incoming_damage(bill), 4);
        f.play(Side::Player, twisted(Attack, 2, Twist::Appeal))
            .unwrap();
        assert_eq!(f.incoming_damage(bill), 6);
    }

    #[test]
    fn a_partial_shield_break_reduces_the_councillors_first_hit() {
        use CardKind::*;
        let mut f = fight();
        f.passive = Passive::BrokenPromise;
        f.enemy_state.shield = 5;
        let plan = [card(Defense, 3), card(Attack, 2), card(Attack, 2)];
        assert_eq!(f.incoming_damage(plan), 8);
        f.play(Side::Player, card(Attack, 3)).unwrap();
        assert_eq!(f.incoming_damage(plan), 7);
        f.play(Side::Player, card(Attack, 2)).unwrap();
        assert_eq!(f.incoming_damage(plan), 5);
    }

    #[test]
    fn only_a_final_recover_cancels_overtime_even_on_a_four() {
        use CardKind::*;
        let mut f = fight();
        f.passive = Passive::Overtime;
        let recover = twisted(Defense, 1, Twist::Recover);
        for c in [card(Attack, 1), recover, card(Attack, 1)] {
            f.play(Side::Player, c).unwrap();
        }
        assert_eq!(f.next_actions(), 2);
        f.play(Side::Player, recover).unwrap();
        assert_eq!(f.next_actions(), 3);
        f.begin_enemy_turn();
        f.play(Side::Enemy, card(Attack, 1)).unwrap();
        f.prepare_round(&mut Rng::new(1));
        assert_eq!(f.cards_left, 3);
        assert!(!f.player_state.last_was_recover);
    }

    #[test]
    fn two_files_waive_the_shield_only_on_the_phase_changing_appeal() {
        for files in 0..=3 {
            let mut f = fight();
            f.passive = Passive::Review;
            f.resolve = 17;
            f.player_state.files = files;
            let appeal = twisted(CardKind::Attack, 2, Twist::Appeal);
            let result = f.play(Side::Player, appeal).unwrap();
            assert_eq!(f.passive, Passive::Viva);
            assert_eq!(result.triggered, Passive::Review);
            assert_eq!(result.phase_shield, if files < 2 { 3 } else { 0 });
            assert_eq!(f.enemy_state.shield, result.phase_shield);
            assert_eq!(f.player_state.files, 0);
        }
    }

    #[test]
    fn stealing_the_last_shield_prevents_a_broken_promise() {
        use CardKind::*;
        let mut f = fight();
        f.passive = Passive::BrokenPromise;
        f.enemy_state.shield = 2;
        let reply = [card(Attack, 3); 2];
        assert_eq!(f.incoming_damage(reply), 8);
        let stolen = f
            .play(Side::Player, twisted(Attack, 1, Twist::Plagiarise))
            .unwrap();
        assert_eq!((stolen.stolen, stolen.damage), (2, 1));
        assert_eq!(f.incoming_damage(reply), 4);
    }

    #[test]
    fn conditional_first_hit_perks_match_the_visible_plan() {
        use CardKind::*;
        for (perk, expected) in [
            (Passive::Tenure, 5),
            (Passive::CreditTheft, 6),
            (Passive::Deposit, 5),
            (Passive::TouristPrice, 4),
            (Passive::BrokenPromise, 4),
            (Passive::SoundBite, 5),
            (Passive::SpareChange, 4),
        ] {
            let mut f = fight();
            f.passive = perk;
            f.round = 5;
            f.player_state.last_was_attack = true;
            f.player_state.temporary = 3;
            f.enemy_state.shield = 1;
            let plan = [card(Attack, 3); 2];
            let preview = f.forecast(plan).collect::<Vec<_>>();
            assert_eq!(preview[0].triggered, perk);
            assert_eq!((preview[0].damage, preview[1].damage), (expected, 3));
            f.begin_enemy_turn();
            assert_eq!(f.forecast(plan).collect::<Vec<_>>(), preview);
            for (play, expected) in plan.into_iter().zip(preview) {
                assert_eq!(f.play(Side::Enemy, play).unwrap(), expected);
            }
        }
    }

    #[test]
    fn street_bonuses_respond_to_how_the_student_finishes_the_turn() {
        use CardKind::*;
        let mut f = fight();
        f.cards_left = 2;
        f.passive = Passive::SoundBite;
        assert_eq!(f.first_hit_bonus(), 0);
        f.play(Side::Player, card(Attack, 1)).unwrap();
        assert_eq!(f.first_hit_bonus(), 2);
        f.passive = Passive::SpareChange;
        assert_eq!(f.first_hit_bonus(), 1);
        f.play(Side::Player, card(Defense, 1)).unwrap();
        assert_eq!(f.first_hit_bonus(), 0);
        f.passive = Passive::SoundBite;
        assert_eq!(f.first_hit_bonus(), 0);
    }

    #[test]
    fn a_repeat_and_unspent_chain_are_separate_first_hit_penalties() {
        use CardKind::*;
        let mut f = fight();
        f.passive = Passive::RepeatCustomer;
        f.play(Side::Player, card(Expose, 1)).unwrap();
        f.play(Side::Player, card(Defense, 1)).unwrap();
        assert_eq!(f.first_hit_bonus(), 0);
        f.play(Side::Player, card(Defense, 2)).unwrap();
        assert_eq!(f.first_hit_bonus(), 2);
        f.passive = Passive::FinePrint;
        assert_eq!(f.first_hit_bonus(), 2);
        f.play(Side::Player, card(Attack, 1)).unwrap();
        assert_eq!(f.first_hit_bonus(), 0);
        f.passive = Passive::RepeatCustomer;
        assert_eq!(f.first_hit_bonus(), 2);
    }

    #[test]
    fn the_pickpocket_takes_shield_and_the_collector_only_matches_it() {
        use CardKind::*;
        for (perk, setup) in [(Passive::LightFingers, Expose), (Passive::MatchedGiving, Defense)] {
            for shield in [0, 1, 4] {
                let mut f = fight();
                f.passive = perk;
                f.player_state.shield = shield;
                let plan = [card(setup, 1), card(CashIn, 2)];
                let preview = f.forecast(plan).collect::<Vec<_>>();
                f.begin_enemy_turn();
                let first = f.play(Side::Enemy, plan[0]).unwrap();
                assert_eq!(first, preview[0]);
                let stolen = if setup == Expose { shield.min(1) } else { 0 };
                let bank = if setup == Defense { 1 + shield.min(2) } else { stolen };
                assert_eq!(first.stolen, stolen);
                assert_eq!(f.player_state.shield, shield - stolen);
                assert_eq!(f.enemy_state.shield, bank);
                let hit = f.play(Side::Enemy, plan[1]).unwrap();
                assert_eq!(hit, preview[1]);
                assert_eq!(hit.shield_spent, bank);
            }
        }
    }

    #[test]
    fn silence_hangover_and_overtime_have_distinct_costs() {
        use CardKind::*;
        let mut f = fight();
        f.passive = Passive::Silence;
        f.play(Side::Enemy, card(Defense, 1)).unwrap();
        assert_eq!(f.player_state.weak, 1);
        let mut f = fight();
        f.passive = Passive::Hangover;
        f.player_state.shield = 1;
        assert_eq!(f.incoming_damage([card(Attack, 3); 2]), 3);
        let mut f = fight();
        f.passive = Passive::Overtime;
        for _ in 0..3 {
            f.play(Side::Player, card(Defense, 1)).unwrap();
        }
        f.begin_enemy_turn();
        f.prepare_round(&mut Rng::new(1));
        assert_eq!(f.cards_left, 2);
        f.prepare_round(&mut Rng::new(1));
        assert_eq!(f.cards_left, 3);
    }

    #[test]
    fn viva_starts_after_both_hits_and_weakness_counters_its_bonus() {
        use CardKind::*;
        let mut f = fight();
        f.passive = Passive::Review;
        let play = f.play(Side::Player, card(DoubleStrike, 8)).unwrap();
        assert_eq!((play.damage, play.phase_shield), (16, 3));
        assert_eq!(f.passive, Passive::Viva);
        assert_eq!(f.incoming_damage([card(Attack, 3)]), 4);
        f.play(Side::Player, card(Expose, 2)).unwrap();
        assert_eq!(f.incoming_damage([card(Attack, 3)]), 1);
        let last = f.play(Side::Player, card(Attack, 3)).unwrap();
        assert_eq!((last.blocked, last.phase_shield), (3, 0));
    }
}
