//! Same-turn follow-ups for the campaign, practice and Routes fans.
use crate::{battle_feedback::BattlePlayback, state::Fonts};
use bevy::prelude::*;
use ht_battle::{Card, Fight, Side};
use ht_battle_view::ReducedMotion;
use ht_cards_view::animation::FanCard;

const MINT: Color = Color::srgb(0.39, 1., 0.79);

#[derive(Component)]
pub(crate) struct Slot {
    index: usize,
    picked: bool,
    // Extra HP removed by this attack for each possible setup slot.
    gains: Vec<i32>,
}

#[derive(Component)]
pub(crate) struct Bonus {
    index: usize,
    shown: i32,
}

// Resolve on copies only when the hand is rebuilt. Using actual damage accounts
// for split hits, weakness, shield theft and overkill without duplicating rules.
fn gains(fight: &Fight, hand: &[Card], index: usize) -> Vec<i32> {
    let attack = hand[index];
    let locked = fight.locked_slots();
    if fight.cards_left < 2 || index < locked || !attack.kind.is_attack() {
        return vec![];
    }
    let Ok(base) = fight.clone().play(Side::Player, attack) else {
        return vec![];
    };
    hand.iter()
        .enumerate()
        .map(|(i, &setup)| {
            if i < locked || setup.kind.is_attack() {
                return 0;
            }
            let mut next = fight.clone();
            next.play(Side::Player, setup)
                .and_then(|_| next.play(Side::Player, attack))
                .map_or(0, |hit| (hit.damage - base.damage).max(0))
        })
        .collect()
}

pub(crate) fn slot(fight: &Fight, hand: &[Card], index: usize, picked: bool) -> impl Bundle {
    (
        Slot {
            index,
            picked,
            gains: gains(fight, hand, index),
        },
        Outline::new(px(2.), px(0.), Color::NONE),
        BoxShadow::default(),
    )
}

pub(crate) fn badge(row: &mut ChildSpawnerCommands, fonts: &Fonts, index: usize, width: f32) {
    let scale = (width / 205.).clamp(0.76, 1.05);
    row.spawn((
        Bonus { index, shown: 0 },
        Text::default(),
        TextColor(crate::palette::INK),
        TextFont::from_font_size(15. * scale).with_font(fonts.bold.clone()),
        BackgroundColor(MINT),
        Node {
            display: Display::None,
            padding: UiRect::axes(px(5. * scale), px(2.)),
            ..default()
        },
        Pickable::IGNORE,
    ));
}

pub(crate) fn highlight(
    playback: Res<BattlePlayback>,
    reduced: Res<ReducedMotion>,
    time: Res<Time>,
    mut cards: Query<(&FanCard, &Slot, &mut Outline, &mut BoxShadow)>,
    mut badges: Query<(&mut Bonus, &mut Text, &mut Node)>,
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
    for (_, slot, mut edge, mut shadow) in &mut cards {
        let gain = focus.and_then(|i| slot.gains.get(i)).copied().unwrap_or(0);
        if gain > 0 {
            edge.color = MINT;
            let color = MINT.with_alpha(0.64 + 0.14 * pulse);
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
        if let Some((mut bonus, mut label, mut node)) = badges
            .iter_mut()
            .find(|(b, ..)| b.index == slot.index && b.shown != gain)
        {
            bonus.shown = gain;
            if gain > 0 {
                node.display = Display::Flex;
                label.0 = format!("+{gain}");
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

    fn fight() -> Fight {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight
    }

    #[test]
    fn bonuses_measure_extra_hp_after_shields_and_overkill() {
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
        assert_eq!(gains(&f, &hand, 1)[0], 1);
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
        assert!(gains(&f, &[appeal, guard], 0).is_empty());
        f.cards_left = 1;
        assert!(gains(&f, &hand, 1).is_empty());
    }
}
