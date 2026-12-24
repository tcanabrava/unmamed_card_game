//! Same-turn follow-ups for the campaign, practice and Routes fans.
use crate::{battle_feedback::BattlePlayback, state::Fonts};
use bevy::prelude::*;
use ht_battle::{Card, Fight, Side};
use ht_battle_view::ReducedMotion;
use ht_cards_view::animation::FanCard;
use std::sync::Arc;

const MINT: Color = Color::srgb(0.39, 1., 0.79);
pub(crate) const BLUE: Color = Color::srgb(0.35, 0.87, 1.);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hint {
    Damage(i32),
    Survive(i32),
    Exposed,
    Knockout,
    Step(usize),
}

#[derive(Component)]
pub(crate) struct Slot {
    pub index: usize,
    pub card: Card,
    picked: bool,
    hints: Hints,
}

#[derive(Component)]
pub(crate) struct Bonus {
    index: usize,
    shown: Option<Hint>,
}

#[derive(Clone)]
pub(crate) struct Hints {
    alone: Option<Hint>,
    after: Vec<Option<Hint>>,
    reply: Arc<[Card]>,
}

fn immediate(danger: bool, next: &Fight, hp: i32) -> Option<Hint> {
    if next.resolve == 0 {
        Some(Hint::Knockout)
    } else if danger && hp > 0 {
        Some(Hint::Survive(hp))
    } else if !danger && hp == 0 {
        Some(Hint::Exposed)
    } else {
        None
    }
}

/// Reevaluate the next single play only when the player edits the sequence.
/// The hand stays in its original order, including any impounded card.
pub(crate) fn next_hints<'a>(
    plan: &crate::battle_rehearsal::Rehearsal,
    slots: impl Iterator<Item = &'a Slot>,
) -> Vec<(usize, Hint)> {
    let mut slots = slots.peekable();
    let (Some(last), Some(&first)) = (plan.last(), slots.peek()) else {
        return vec![];
    };
    let fight = &last.after;
    if plan.finished() {
        return vec![];
    }
    let remaining = |f: &Fight| f.patience - f.incoming_damage(first.hints.reply.iter().copied());
    let danger = remaining(fight) <= 0;
    slots
        .filter_map(|slot| {
            if slot.index < fight.locked_slots() || plan.number(slot.index).is_some() {
                return None;
            }
            let mut next = fight.clone();
            next.play(Side::Player, slot.card).ok()?;
            Some((slot.index, immediate(danger, &next, remaining(&next))?))
        })
        .collect()
}

/// One row per follow-up, indexed by setup slot. Resolve on copies only when
/// the hand changes. Identical cards in different slots can form a pair.
pub(crate) fn follow_ups(fight: &Fight, hand: &[Card], plan: &[Card]) -> Vec<Hints> {
    let mut hints = vec![
        Hints {
            alone: None,
            after: vec![None; hand.len()],
            reply: Arc::from(plan),
        };
        hand.len()
    ];
    let locked = fight.locked_slots();
    if fight.cards_left == 0 {
        return hints;
    }
    let remaining = |f: &Fight| f.patience - f.incoming_damage(plan.iter().copied());
    let danger = remaining(fight) <= 0;
    let singles: Vec<_> = hand
        .iter()
        .enumerate()
        .map(|(i, &card)| {
            let mut next = fight.clone();
            if i < locked || next.play(Side::Player, card).is_err() {
                return None;
            }
            let hp = remaining(&next);
            hints[i].alone = immediate(danger, &next, hp);
            Some((next, hp))
        })
        .collect();
    if fight.cards_left < 2 {
        return hints;
    }
    for (i, first) in singles.iter().enumerate() {
        let Some((setup, setup_hp)) = first else {
            continue;
        };
        if setup.resolve == 0 {
            continue;
        }
        for (j, second) in singles.iter().enumerate() {
            let Some((alone, alone_hp)) = second else {
                continue;
            };
            // Only advertise a defensive pair when both plays are necessary.
            let rescue = danger && *setup_hp == 0 && *alone_hp == 0;
            if i == j || !(hand[j].kind.is_attack() || rescue) {
                continue;
            }
            let mut pair = setup.clone();
            if pair.play(Side::Player, hand[j]).is_err() {
                continue;
            }
            let bonus = !hand[i].kind.is_attack() && pair.resolve < alone.resolve;
            hints[j].after[i] = if pair.resolve == 0 {
                Some(Hint::Knockout)
            } else {
                let hp = remaining(&pair);
                if hp == 0 && (*setup_hp > 0 || bonus) {
                    // A boosted hit can spend the very shield that kept us alive.
                    Some(Hint::Exposed)
                } else if rescue && hp > 0 {
                    Some(Hint::Survive(hp))
                } else if bonus {
                    Some(Hint::Damage(alone.resolve - pair.resolve))
                } else {
                    None
                }
            };
        }
    }
    hints
}

pub(crate) fn slot(hints: Hints, index: usize, card: Card, picked: bool) -> impl Bundle {
    (
        Slot {
            index,
            card,
            picked,
            hints,
        },
        Outline::new(px(2.), px(0.), Color::NONE),
        BoxShadow::default(),
    )
}

pub(crate) fn badge(art: &mut ChildSpawnerCommands, fonts: &Fonts, index: usize, width: f32) {
    let scale = (width / 205.).clamp(0.76, 1.05);
    art.spawn((
        Bonus { index, shown: None },
        Text::default(),
        TextColor(crate::palette::INK),
        TextFont::from_font_size(15. * scale).with_font(fonts.bold.clone()),
        BackgroundColor(MINT),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            // Both edges can be covered by neighboring cards in the fan.
            left: Val::Percent(39.),
            bottom: px(0.),
            border: UiRect::all(px(2.)),
            padding: UiRect::axes(px(5. * scale), px(2.)),
            ..default()
        },
        BorderColor::all(crate::palette::INK),
        Pickable::IGNORE,
    ));
}

/// Open the overlap to the right of a raised card, where the next title
/// starts. Taper the shift near the two piles and keep the original arc.
fn fan_shift(index: usize, count: usize, focus: Option<usize>) -> f32 {
    let Some(i) = focus.filter(|i| i + 1 < count) else {
        return 0.;
    };
    let from_edge = if index <= i { index } else { count - 1 - index };
    let gap = 0.06 + 0.04 * from_edge.min(2) as f32;
    if index <= i { -gap } else { gap }
}

pub(crate) fn highlight(
    playback: Res<BattlePlayback>,
    reduced: Res<ReducedMotion>,
    time: Res<Time>,
    mut cards: Query<(&mut FanCard, &Slot, &mut Outline, &mut BoxShadow, &Node)>,
    mut badges: Query<(&mut Bonus, &mut Text, &mut Node, &mut BackgroundColor), Without<Slot>>,
) {
    let focus = if playback.busy() {
        None
    } else {
        cards
            .iter()
            .filter(|(fan, slot, ..)| slot.picked || fan.hovered)
            .max_by_key(|(_, slot, ..)| slot.picked)
            .map(|(_, slot, ..)| slot.index)
    };
    let pulse = if reduced.0 {
        0.
    } else {
        (time.elapsed_secs() * 4.).sin()
    };
    for (mut fan, slot, mut edge, mut shadow, node) in &mut cards {
        if let Val::Px(width) = node.width {
            let shift = px(width * fan_shift(slot.index, slot.hints.after.len(), focus));
            if fan.rest.translation.x != shift {
                fan.rest.translation.x = shift;
                // Keep a hovered card under the pointer until selection.
                if slot.picked {
                    fan.hover.translation.x = shift;
                }
            }
        }
        let hint = match (&playback.rehearsal, focus) {
            _ if playback.busy() => None,
            (Some(plan), _) if plan.last().is_some() => plan.hint(slot.index),
            (None, Some(i)) if i != slot.index => slot.hints.after.get(i).copied().flatten(),
            _ => slot.hints.alone,
        };
        if let Some(value) = hint {
            edge.color = match value {
                Hint::Damage(_) => MINT,
                Hint::Survive(_) => BLUE,
                Hint::Exposed => crate::palette::BAD,
                Hint::Knockout => crate::palette::GOLD,
                Hint::Step(_) => crate::battle_rehearsal::VIOLET,
            };
            let color = edge.color.with_alpha(0.64 + 0.14 * pulse);
            if let Some(glow) = shadow.0.first_mut() {
                glow.color = color;
            } else {
                *shadow = BoxShadow::new(color, px(0.), px(0.), px(4.), px(12.));
            }
        } else if edge.color != Color::NONE {
            edge.color = Color::NONE;
            *shadow = BoxShadow::default();
        } else {
            continue;
        }
        if let Some((mut bonus, mut label, mut node, mut fill)) = badges
            .iter_mut()
            .find(|(b, ..)| b.index == slot.index && b.shown != hint)
        {
            bonus.shown = hint;
            if let Some(value) = hint {
                node.display = Display::Flex;
                fill.0 = edge.color;
                label.0 = match value {
                    Hint::Damage(gain) => format!("+{gain}"),
                    Hint::Survive(hp) => format!("♥ {hp}"),
                    Hint::Exposed => "♥ 0".into(),
                    Hint::Knockout => "KO".into(),
                    Hint::Step(n) => format!("#{n}"),
                };
            } else {
                node.display = Display::None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_battle::{CardKind::*, Passive, Twist};

    #[test]
    fn spread_only_around_a_card_with_a_right_neighbor() {
        for i in 0..5 {
            assert_eq!(fan_shift(i, 5, None), 0.);
            assert_eq!(fan_shift(i, 5, Some(4)), 0.);
        }
        for focus in 0..4 {
            let shift = |i| fan_shift(i, 5, Some(focus));
            assert!(shift(focus + 1) - shift(focus) > 0.19);
            assert!(shift(0).abs() <= 0.06 && shift(4).abs() <= 0.06);
        }
    }

    fn gains(f: &Fight, hand: &[Card], index: usize) -> Vec<i32> {
        follow_ups(f, hand, &[])[index]
            .after
            .iter()
            .map(|hint| match hint {
                Some(Hint::Damage(n)) => *n,
                _ => 0,
            })
            .collect()
    }

    #[test]
    fn both_cards_must_be_needed_to_survive_the_full_reply() {
        let mut f = fight();
        f.patience = 2;
        f.enemy_cards_left = 2;
        let hand = [
            Card::new(Defense, 3),
            Card::new(Expose, 2),
            Card::new(Defense, 6),
        ];
        let plan = [Card::new(PowerTrip, 1), Card::new(Attack, 6)];
        let before = f.clone();
        let hints = follow_ups(&f, &hand, &plan);
        assert_eq!(hints[0].after, [None, Some(Hint::Survive(1)), None]);
        assert_eq!(hints[1].after, [Some(Hint::Survive(1)), None, None]);
        assert_eq!(hints[2].after, [None; 3]);
        assert_eq!(f, before);
        f.patience = 1;
        assert_eq!(follow_ups(&f, &hand, &plan)[0].after[1], None);
        f.patience = 2;
        f.passive = Passive::Impound;
        f.round = 2;
        assert_eq!(follow_ups(&f, &hand, &plan)[1].after[0], None);
        f.passive = Passive::None;
        f.cards_left = 1;
        let last = follow_ups(&f, &hand, &plan);
        assert_eq!(last[0].after[1], None);
        assert_eq!(last[0].alone, None);
        assert_eq!(last[2].alone, Some(Hint::Survive(2)));
        f.cards_left = 0;
        assert_eq!(follow_ups(&f, &hand, &plan)[2].alone, None);
    }

    #[test]
    fn rescue_accounts_for_tenure_and_distinct_copies_of_a_card() {
        let mut f = fight();
        f.round = 2;
        f.passive = Passive::Tenure;
        f.patience = 2;
        let plan = [Card::new(Attack, 5)];
        let hand = [Card::new(Defense, 4), Card::new(Attack, 1)];
        assert_eq!(
            follow_ups(&f, &hand, &plan)[0].after[1],
            Some(Hint::Survive(1))
        );
        let hand = [Card::new(Defense, 4); 2];
        assert_eq!(
            follow_ups(&f, &hand, &plan)[0].after,
            [None, Some(Hint::Survive(2))]
        );
    }

    fn fight() -> Fight {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight
    }

    #[test]
    fn bonuses_measure_extra_hp_after_shields_and_promote_a_finishing_hit() {
        let mut f = fight();
        let hand = [
            Card::new(WebSearch, 3),
            Card::new(DoubleStrike, 1),
            Card::new(DoubleStrike, 1),
            Card::new(PowerTrip, 1),
        ];
        let before = f.clone();
        assert_eq!(gains(&f, &hand, 1), [6, 0, 0, 0]);
        assert_eq!(gains(&f, &hand, 2), [6, 0, 0, 0]);
        assert_eq!(f, before);
        f.enemy_state.shield = 4;
        assert_eq!(gains(&f, &hand, 1)[0], 4);
        f.enemy_state.shield = 8;
        assert_eq!(gains(&f, &hand, 1)[0], 0);
        f.enemy_state.shield = 0;
        f.resolve = 3;
        assert_eq!(follow_ups(&f, &hand, &[])[1].after[0], Some(Hint::Knockout));
    }

    #[test]
    fn spending_protection_warns_before_and_after_the_guard() {
        let mut f = fight();
        f.patience = 3;
        let hand = [Card::new(Defense, 3), Card::new(CashIn, 2)];
        let plan = [Card::new(Attack, 4)];
        let before = f.clone();
        let hints = follow_ups(&f, &hand, &plan);
        assert_eq!(hints[0].alone, Some(Hint::Survive(2)));
        assert_eq!(hints[1].alone, None);
        assert_eq!(hints[1].after[0], Some(Hint::Exposed));
        assert_eq!(f, before);
        f.play(Side::Player, hand[0]).unwrap();
        f.cards_left = 1;
        assert_eq!(
            follow_ups(&f, &hand[1..], &plan)[0].alone,
            Some(Hint::Exposed)
        );
        f.resolve = 6;
        assert_eq!(
            follow_ups(&f, &hand[1..], &plan)[0].alone,
            Some(Hint::Knockout)
        );
        f.enemy_state.shield = 1;
        assert_eq!(
            follow_ups(&f, &hand[1..], &plan)[0].alone,
            Some(Hint::Exposed)
        );
    }

    #[test]
    fn a_knockout_can_follow_an_attack_but_cannot_be_a_setup() {
        let mut f = fight();
        f.resolve = 6;
        let hand = [
            Card::new(Attack, 2),
            Card::new(DoubleStrike, 2),
            Card::new(Attack, 6),
        ];
        let hints = follow_ups(&f, &hand, &[Card::new(Attack, 20)]);
        assert_eq!(hints[1].after[0], Some(Hint::Knockout));
        assert_eq!(hints[0].after[1], Some(Hint::Knockout));
        assert_eq!(hints[2].alone, Some(Hint::Knockout));
        assert_eq!(hints[1].after[2], None);
        assert_eq!(hints[1].after[1], None);
        f.cards_left = 1;
        assert_eq!(follow_ups(&f, &hand, &[])[1].after[0], None);
    }

    #[test]
    fn only_legal_follow_ups_include_guard_files_and_chain() {
        let mut f = fight();
        let mut guard = Card::new(Defense, 3);
        guard.twist = Twist::File;
        let mut appeal = Card::new(CashIn, 2);
        appeal.twist = Twist::Appeal;
        let hand = [guard, appeal, guard];
        assert_eq!(gains(&f, &hand, 1), [6, 0, 6]);
        f.player_state.files = 3;
        assert_eq!(gains(&f, &hand, 1), [4, 0, 4]);
        f.passive = Passive::Impound;
        f.round = 2;
        assert_eq!(gains(&f, &hand, 1), [0, 0, 4]);
        assert_eq!(gains(&f, &[appeal, guard], 0), [0, 0]);
        f.cards_left = 1;
        assert_eq!(gains(&f, &hand, 1), [0, 0, 0]);
    }
}
