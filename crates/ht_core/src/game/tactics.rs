//! Choose a visible reply once, before the student acts. A signature is a
//! preference for two real cards, never an extra attack or a hidden modifier.
use crate::{
    GameData,
    data::{BattleProfile, Enemy},
    message::{Message, msg},
};
use ht_battle::{CardKind, Fight, Passive};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signature {
    setup: &'static str,
    payoff: &'static str,
    key: &'static str,
}

impl BattleProfile {
    pub fn enemy_deck(&self, enemy: &Enemy) -> Vec<String> {
        let mut deck = enemy.deck.clone();
        if self.reinforce
            && let Some(s) = Signature::for_perk(enemy.passive)
            && deck.iter().any(|id| id == s.payoff)
        {
            deck.push(s.payoff.into());
        }
        deck
    }
}

impl Signature {
    fn for_perk(perk: Passive) -> Option<Self> {
        use Passive::*;
        let (setup, payoff, key) = match perk {
            None | Foreclosure | NotListening | FiveMinutes => return Option::None,
            Tenure => ("broken_projector", "read_my_book", "professor"),
            RedTape => ("missing_document", "renewal_pending", "office"),
            Deposit => ("only_luxembourgish", "three_months_deposit", "landlord"),
            Overtime => ("family", "clock_out", "manager"),
            Surcharge => ("menu_mismatch", "mandatory_tip", "waiter"),
            Impound => ("you_match_a_description", "fine_for_loitering", "police"),
            BrokenPromise => ("subcommittee", "rent_vote", "councillor"),
            CreditTheft => ("skip_meeting", "firm_reply", "colleague"),
            Hangover => ("unsolicited_debate", "wants_to_fight", "drunk"),
            Silence => ("silence_please", "phones_in_the_box", "proctor"),
            TouristPrice => ("tourist_crowd", "gluhwein_price", "vendor"),
            SoundBite => ("open_mic", "class_solidarity", "campaigner"),
            SpareChange => ("count_it_out", "coffee_shortfall", "beggar"),
            RepeatCustomer => ("student_rate", "self_employed", "dealer"),
            LightFingers => ("dropped_something", "missing_wallet", "pickpocket"),
            MatchedGiving => ("matching_donation", "tin_rattle", "collector"),
            FinePrint => ("just_a_signature", "minimum_donation", "petition"),
            Review => ("attachment_missing", "rewrite_chapter", "review"),
            Viva => ("cite_my_paper", "overwhelming_case", "viva"),
        };
        Some(Self { setup, payoff, key })
    }

    pub fn name(self) -> Message {
        msg(format!("battle-duo-{}", self.key))
    }

    pub fn counter(self) -> Message {
        msg(format!("battle-counter-{}", self.key))
    }

    /// The index is the payoff in the announced plan. Crossing the supervisor's
    /// health threshold changes the next deal, never the existing promise.
    pub fn find(perk: Passive, plan: &[String]) -> Option<(usize, Self)> {
        let duo = Self::for_perk(perk)?;
        let position = |s: Self| {
            plan.windows(2)
                .position(|pair| pair[0] == s.setup && pair[1] == s.payoff)
                .map(|i| (i + 1, s))
        };
        position(duo).or_else(|| {
            if perk == Passive::Viva {
                position(Self::for_perk(Passive::Review)?)
            } else {
                None
            }
        })
    }
}

/// Campaign and practice offer five cards. Routes offers its existing draw.
/// Work with hand indices so duplicate copies can never be spent twice.
pub fn enemy_plan(data: &GameData, fight: &Fight, hand: &[String]) -> Vec<String> {
    let count = (fight.enemy_cards_left as usize).min(hand.len());
    if count == 0 {
        return vec![];
    }
    let card = |i: usize| data.enemy_cards[&hand[i]].battle;
    let pair = Signature::for_perk(fight.passive)
        .filter(|_| count >= 2)
        .and_then(|s| {
            let setup = hand.iter().position(|id| id == s.setup)?;
            let payoff = hand.iter().position(|id| id == s.payoff)?;
            (!card(setup).kind.is_attack() && card(payoff).kind.is_attack())
                .then_some((setup, payoff))
        });
    let mut order: Vec<_> = (0..hand.len()).collect();
    // Keep the opening deals reproducible. From round two, choose a closer
    // and supporting cards using only the public state at the deal.
    let style = if fight.round > 1 || fight.pressure.adaptive {
        fight.passive
    } else {
        Passive::None
    };
    let guard = hand
        .iter()
        .position(|id| data.enemy_cards[id].battle.kind == CardKind::Defense);
    let can_fund = count >= 2 && guard.is_some();
    // A committee delay sets up a U-turn. The vendor stalls when the
    // student's allies already cover the tourist surcharge.
    let stall = match style {
        Passive::BrokenPromise => fight.round.is_multiple_of(2),
        Passive::TouristPrice => fight.player_state.shield > 0,
        _ => false,
    };
    if count == 1
        && !fight.pressure.adaptive
        && stall
        && fight.enemy_state.shield == 0
        && let Some(i) = guard
    {
        return vec![hand[i].clone()];
    }
    let attack = pair.map(|(_, hit)| hit).or_else(|| {
        order
            .iter()
            .copied()
            .filter(|&i| card(i).kind.is_attack())
            .max_by_key(|&i| {
                let c = card(i);
                let prefer = match style {
                    Passive::Tenure => {
                        fight.enemy_state.power > 0 && c.kind == CardKind::DoubleStrike
                    }
                    Passive::Deposit | Passive::RedTape | Passive::TouristPrice | Passive::MatchedGiving => {
                        can_fund && c.kind == CardKind::CashIn
                    }
                    Passive::LightFingers => c.kind == CardKind::CashIn
                        && (can_fund || fight.player_state.shield > 0),
                    Passive::Overtime => fight.cards_left == 2 && c.kind == CardKind::DoubleStrike,
                    Passive::CreditTheft | Passive::Hangover | Passive::Silence | Passive::RepeatCustomer => {
                        c.kind == CardKind::DoubleStrike
                    }
                    _ => false,
                };
                (prefer, c.power)
            })
    });
    order.retain(|&i| Some(i) != attack && pair.is_none_or(|(setup, _)| i != setup));
    order.sort_by_key(|&i| {
        let c = card(i);
        // Later opponents try to finish a vulnerable student. Never change
        // the committed plan after the player has started spending cards.
        let finish = fight.pressure.adaptive && fight.patience <= 6 && c.kind.is_attack();
        (!finish, priority(style, fight, c.kind), -c.power)
    });
    order.truncate(count - usize::from(attack.is_some()) - usize::from(pair.is_some()));
    if let Some((setup, payoff)) = pair {
        // Spend the intended chain before a spare attack can consume it.
        // Keep a second Guard for next round instead of doubling a Cash In.
        let split = order
            .iter()
            .position(|&i| {
                card(i).kind.is_attack()
                    || (card(i).kind == CardKind::Defense
                        && card(payoff).kind == CardKind::CashIn
                        && (card(setup).kind == CardKind::Defense
                            || (style == Passive::Impound && fight.locked_slots() > 0)))
            })
            .unwrap_or(order.len());
        order.splice(split..split, [setup, payoff]);
    } else {
        order.extend(attack);
    }
    order.into_iter().map(|i| hand[i].clone()).collect()
}

/// Smaller ranks go first. A signature always gets its two reserved slots.
fn priority(style: Passive, fight: &Fight, kind: CardKind) -> u8 {
    use CardKind::*;
    use Passive::*;
    let preferred = match style {
        Tenure if fight.enemy_state.growth > 0 => kind == WebSearch,
        Tenure => kind == PowerTrip,
        RedTape => kind == Expose,
        Deposit | Impound | Silence | TouristPrice | MatchedGiving => kind == Defense,
        BrokenPromise if fight.enemy_state.shield == 0 => kind == Defense,
        BrokenPromise => kind == Expose,
        Overtime if fight.cards_left == 2 => kind.is_attack(),
        Overtime | CreditTheft | Hangover | SpareChange | RepeatCustomer => kind == WebSearch,
        Surcharge if fight.player_state.weak > 0 => kind.is_attack(),
        Surcharge | Review | SoundBite | LightFingers | FinePrint => kind == Expose,
        Viva => kind == WebSearch,
        None | Foreclosure | NotListening | FiveMinutes => false,
    };
    if preferred {
        return 0;
    }
    match kind {
        PowerTrip => 1,
        WebSearch => 2,
        Expose | Defense => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use std::sync::OnceLock;

    fn data() -> &'static GameData {
        static DATA: OnceLock<GameData> = OnceLock::new();
        DATA.get_or_init(|| {
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap()
        })
    }

    fn fight(passive: Passive, actions: u32) -> Fight {
        let mut f = Fight::start("test", 20, 12, vec!["x".into()], &mut Rng::new(1));
        f.passive = passive;
        f.enemy_cards_left = actions;
        f
    }

    #[test]
    fn signatures_are_playable_from_every_deck_and_respect_the_roll() {
        let data = data();
        for enemy in data.enemies.values() {
            for passive in std::iter::once(enemy.passive)
                .chain((enemy.passive == Passive::Review).then_some(Passive::Viva))
            {
                let s = Signature::for_perk(passive).unwrap();
                assert!(!s.name().english().starts_with("battle-"));
                assert!(!s.counter().english().starts_with("battle-"));
                let hand = &enemy.deck;
                for actions in 0..=4 {
                    let f = fight(passive, actions);
                    let plan = enemy_plan(data, &f, hand);
                    assert_eq!(plan.len(), actions as usize);
                    assert_eq!(plan, enemy_plan(data, &f, hand));
                    let mut available = hand.clone();
                    for id in &plan {
                        let i = available
                            .iter()
                            .position(|candidate| candidate == id)
                            .unwrap();
                        available.remove(i);
                    }
                    assert_eq!(
                        Signature::find(passive, &plan).map(|(_, combo)| combo),
                        (actions >= 2).then_some(s),
                        "{}",
                        enemy.id
                    );
                    if actions == 2 {
                        assert_eq!(plan, [s.setup, s.payoff]);
                        let result = f
                            .forecast(plan.iter().map(|id| data.enemy_cards[id].battle))
                            .last()
                            .unwrap();
                        assert!(result.damage > data.enemy_cards[s.payoff].battle.power);
                    }
                }
            }
        }
    }

    #[test]
    fn missing_setup_never_creates_a_combo_or_draws_a_replacement() {
        let f = fight(Passive::Tenure, 4);
        let hand = ["you_are_late".into(), "read_my_book".into()];
        let plan = enemy_plan(data(), &f, &hand);
        assert_eq!(plan, hand);
        assert!(Signature::find(f.passive, &plan).is_none());
    }

    #[test]
    fn landlord_keeps_the_extra_guard_and_police_can_spend_theirs() {
        let guard = "only_luxembourgish";
        let cash = "three_months_deposit";
        let hand = [guard.into(), guard.into(), cash.into()];
        let plan = enemy_plan(data(), &fight(Passive::Deposit, 3), &hand);
        assert_eq!(plan, [guard, cash, guard]);
        let hand = [
            "fine_for_loitering".into(),
            "you_match_a_description".into(),
            "papers_please".into(),
        ];
        let plan = enemy_plan(data(), &fight(Passive::Impound, 3), &hand);
        assert_eq!(
            plan,
            [
                "papers_please",
                "you_match_a_description",
                "fine_for_loitering"
            ]
        );
    }

    #[test]
    fn later_deals_adapt_to_visible_modifiers_without_changing_the_opening() {
        let plan = |f: &Fight, hand: &[&str]| {
            enemy_plan(
                data(),
                f,
                &hand.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            )
        };
        let mut f = fight(Passive::Tenure, 2);
        let class = [
            "attendance_mandatory",
            "you_are_late",
            "unannounced_quiz",
            "read_my_book",
        ];
        f.round = 1;
        assert_eq!(plan(&f, &class), ["attendance_mandatory", "read_my_book"]);
        f.round = 2;
        f.enemy_state.power = 1;
        f.enemy_state.growth = 1;
        assert_eq!(plan(&f, &class), ["unannounced_quiz", "you_are_late"]);
        f.passive = Passive::BrokenPromise;
        f.enemy_cards_left = 1;
        let vote = ["rent_vote", "subcommittee"];
        assert_eq!(plan(&f, &vote), ["subcommittee"]);
        f.enemy_state.shield = 2;
        assert_eq!(plan(&f, &vote), ["rent_vote"]);
        f.passive = Passive::Impound;
        f.enemy_cards_left = 3;
        let patrol = [
            "papers_please",
            "you_match_a_description",
            "fine_for_loitering",
        ];
        assert_eq!(plan(&f, &patrol), [patrol[1], patrol[2], patrol[0]]);
        f.round = 3;
        assert_eq!(plan(&f, &patrol), patrol);
    }

    #[test]
    fn every_later_plan_respects_copies_budget_and_signature() {
        let data = data();
        for enemy in data.enemies.values() {
            for round in 2..=5 {
                for actions in 1..=4 {
                    let mut f = fight(enemy.passive, actions);
                    f.round = round;
                    f.cards_left = 3;
                    f.player_state.shield = 1;
                    f.player_state.weak = 1;
                    for start in 0..enemy.deck.len() {
                        let hand = enemy
                            .deck
                            .iter()
                            .cycle()
                            .skip(start)
                            .take(5)
                            .cloned()
                            .collect::<Vec<_>>();
                        let plan = enemy_plan(data, &f, &hand);
                        assert_eq!(plan.len(), actions as usize);
                        let duo = Signature::for_perk(f.passive).unwrap();
                        let available = |id: &str| hand.iter().any(|card| card == id);
                        if actions >= 2 && available(duo.setup) && available(duo.payoff) {
                            assert!(Signature::find(f.passive, &plan).is_some());
                        }
                        let mut remaining = hand;
                        for id in plan {
                            remaining
                                .remove(remaining.iter().position(|card| card == &id).unwrap());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn viva_honors_the_old_plan_and_changes_the_next_one() {
        let hand = [
            "attachment_missing".into(),
            "rewrite_chapter".into(),
            "cite_my_paper".into(),
            "overwhelming_case".into(),
        ];
        let mut f = fight(Passive::Review, 2);
        let review = enemy_plan(data(), &f, &hand);
        f.passive = Passive::Viva;
        assert_eq!(Signature::find(f.passive, &review).unwrap().1.key, "review");
        let viva = enemy_plan(data(), &f, &hand);
        assert_eq!(Signature::find(f.passive, &viva).unwrap().1.key, "viva");
    }
}
