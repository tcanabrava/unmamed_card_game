//! Rehearse one visible turn. The search has no access to the draw pile or RNG.
use crate::game::{ActionResult, Game, Phase};
use ht_battle::{Card, CardKind, Fight, Side, Standing, Twist};

/// Take just the first action so a bot step can be paused or saved mid-turn.
pub(crate) fn act(game: &mut Game) -> ActionResult {
    let Phase::Encounter(enc) = &game.phase else {
        return Err("not in a battle".into());
    };
    if enc.cards_left == 0 || game.hand.len() <= enc.locked_slots() {
        return game.encounter_pass();
    }
    let hand: Vec<_> = game
        .hand
        .iter()
        .map(|id| game.data.cards[id].battle)
        .collect();
    let reply: Vec<_> = enc
        .enemy_plan
        .iter()
        .map(|id| game.data.enemy_cards[id].battle)
        .collect();
    if let Some(&(slot, turn)) = plan(enc, &hand, &reply, true).first() {
        if turn {
            game.encounter_aim()?;
        }
        game.encounter_play(slot, &[])
    } else {
        game.encounter_pass()
    }
}

/// Prefer a KO, then survival, then a better HP margin after the advertised
/// reply. Break ties with carried resources, then the chance to draw new cards.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Score {
    won: bool,
    alive: bool,
    value: i32,
    resources: i32,
    played: i32,
}

fn score(fight: &Fight, reply: &[Card], played: usize, setup: bool) -> Score {
    let won = fight.standing() == Standing::Won;
    // Someone who has turned to the other opponent finds the reply there.
    let reply = if fight.partner.is_some() {
        &fight.plan
    } else {
        reply
    };
    let resolve = fight.resolve + fight.partner.as_ref().map_or(0, |other| other.resolve);
    let hp = if won {
        fight.patience
    } else {
        fight.patience - fight.incoming_damage(reply.iter().copied())
    };
    let m = &fight.player_state;
    // Setup estimates two future triggers per ally or Grit, one point
    // per stored file, and one missed damage per debt. No hidden draws.
    let carry = if setup && !won {
        2 * (m.growth + m.allies) + m.files - m.debt
    } else {
        0
    };
    Score {
        won,
        alive: hp > 0,
        value: hp - resolve + carry,
        resources: if won {
            0
        } else {
            m.growth + m.allies + m.files - m.debt
        },
        played: if won { -(played as i32) } else { played as i32 },
    }
}

/// Return original hand indices, as in Shift rehearsal. Every prefix is
/// eligible, including passing before Cash In would spend a vital shield.
pub fn choose(fight: &Fight, hand: &[Card], reply: &[Card], setup: bool) -> Vec<usize> {
    let steps = plan(fight, hand, reply, setup);
    steps.into_iter().map(|(slot, _)| slot).collect()
}

/// A slot, and whether to turn to the other opponent first.
pub type Step = (usize, bool);

/// The whole turn, with the best target for every card.
pub fn plan(fight: &Fight, hand: &[Card], reply: &[Card], setup: bool) -> Vec<Step> {
    let mut best = (score(fight, reply, 0, setup), Vec::new());
    search(fight, hand, reply, setup, &mut Vec::new(), &mut best);
    best.1
}

fn search(
    fight: &Fight,
    hand: &[Card],
    reply: &[Card],
    setup: bool,
    path: &mut Vec<Step>,
    best: &mut (Score, Vec<Step>),
) {
    if fight.cards_left == 0 || fight.standing() != Standing::Continues {
        return;
    }
    for (index, &card) in hand.iter().enumerate().skip(fight.locked_slots()) {
        if path.iter().any(|(used, _)| *used == index) {
            continue;
        }
        let aimed = card.kind.is_attack()
            || card.kind == CardKind::Expose
            || card.twist == Twist::Plagiarise;
        for turn in [false, true] {
            let mut next = fight.clone();
            next.promote();
            if turn && !(aimed && next.aim()) {
                continue;
            }
            next.play(Side::Player, card).expect("legal practice card");
            path.push((index, turn));
            let value = score(&next, reply, path.len(), setup);
            if value > best.0 {
                best.0 = value;
                best.1.clone_from(path);
            }
            search(&next, hand, reply, setup, path, best);
            path.pop();
        }
    }
}

/// A real play closes the gap in the fan after every card.
pub fn live_index(path: &[usize], step: usize) -> usize {
    let slot = path[step];
    slot - path[..step].iter().filter(|&&i| i < slot).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use ht_battle::{CardKind::*, Passive};

    fn opening() -> Fight {
        let mut rng = Rng::new(122);
        let mut fight = Fight::start("test", 12, 4, vec!["strike".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.enemy_cards_left = 1;
        fight
    }

    #[test]
    fn keeps_the_shield_if_cashing_in_would_lose_but_spends_it_for_a_ko() {
        let mut fight = opening();
        let hand = [Card::new(CashIn, 2), Card::new(Defense, 4)];
        let reply = [Card::new(Attack, 6)];
        assert_eq!(choose(&fight, &hand, &reply, false), [0, 1]);
        fight.resolve = 7;
        assert_eq!(choose(&fight, &hand, &reply, false), [1, 0]);
        fight.player_state.shield = 4;
        fight.resolve = 12;
        assert!(choose(&fight, &hand[..1], &reply, false).is_empty());
    }

    #[test]
    fn setup_values_future_power_but_always_takes_a_visible_win() {
        let mut fight = opening();
        fight.cards_left = 1;
        let hand = [Card::new(PowerTrip, 1), Card::new(Attack, 1)];
        assert_eq!(choose(&fight, &hand, &[], false), [1]);
        assert_eq!(choose(&fight, &hand, &[], true), [0]);
        fight.resolve = 1;
        assert_eq!(choose(&fight, &hand, &[], true), [1]);
    }

    #[test]
    fn accounts_for_locked_cards_duplicates_and_the_fourth_action() {
        let mut fight = opening();
        let hand = [Card::new(Attack, 3); 5];
        let before = fight.clone();
        assert_eq!(choose(&fight, &hand, &[], false), [0, 1, 2]);
        assert_eq!(fight, before);
        fight.cards_left = 4;
        assert_eq!(choose(&fight, &hand, &[], false), [0, 1, 2, 3]);
        fight.round = 2;
        fight.passive = Passive::Impound;
        fight.cards_left = 2;
        assert_eq!(choose(&fight, &hand, &[], false), [1, 2]);
        let order = [1, 4, 2, 0];
        assert_eq!(
            (0..4).map(|i| live_index(&order, i)).collect::<Vec<_>>(),
            [1, 3, 1, 0]
        );
    }
}
