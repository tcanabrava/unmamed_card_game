//! Two enemies on the stage: who stands where, and what the screen says
//! about the one who is not being aimed at.
use crate::battle_feedback::BattlePlayback;
use crate::prelude::*;
use crate::battle_view::move_label;
use ht_battle::Fight;
use ht_battle_view::{Companion, DialogControl, DialogText, Stage};

/// Who is on the stage: the one being aimed at and the one behind.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Cast {
    pub front: String,
    pub behind: Option<String>,
    /// Whose picture is painted behind them. Aiming does not change the place.
    pub place: String,
}

impl Cast {
    pub fn of(fight: &Fight, data: &GameData) -> Self {
        let pair = data.pair_of(&fight.enemy).filter(|_| fight.anger > 0);
        Self {
            place: pair.map_or(&fight.enemy, |pair| &pair.enemies[0]).clone(),
            front: fight.enemy.clone(),
            behind: fight.partner.as_ref().map(|p| p.enemy.clone()),
        }
    }
}

/// Aiming at the other one, or losing one of them, is no change of scene:
/// they trade places without a curtain.
pub(crate) fn trade_places(state: &UiState, playback: &mut BattlePlayback) {
    let Phase::Encounter(enc) = &state.game.phase else {
        return;
    };
    let together = enc.anger > 0
        && !playback.transition.active()
        && playback.transition.showing.as_ref().is_some_and(|showing| {
            *showing != enc.enemy
                && state
                    .data
                    .pair_of(&enc.enemy)
                    .is_some_and(|pair| pair.has(showing))
        });
    if together {
        playback.transition.showing = Some(enc.enemy.clone());
    }
}

/// What the other one is going to do, on one line of the ticket.
pub(crate) fn second_plan(
    preview: &Fight,
    replies: &[ht_battle::Resolution],
    name: &str,
    tr: impl Fn(UiText) -> String,
) -> Option<String> {
    let other = preview.partner.as_ref()?;
    let tokens: Vec<_> = other
        .plan
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let amount = match replies.get(i) {
                Some(reply) if card.kind.is_attack() => reply
                    .hits
                    .iter()
                    .map(|h| (h.damage + h.blocked).to_string())
                    .collect::<Vec<_>>()
                    .join("+"),
                _ => card.power.to_string(),
            };
            format!("{} {amount}", tr(move_label(card.kind)))
        })
        .collect();
    (!tokens.is_empty()).then(|| format!("{name}:  {}", tokens.join("   ›   ")))
}

/// The plate at the feet of the one behind. A click on either aims at them.
pub(crate) fn plate(
    fight: &Fight,
    stage: &Stage,
    name: String,
    control: Option<DialogControl>,
    tr: impl Fn(UiText) -> String,
) -> Option<Companion> {
    let other = fight.partner.as_ref().filter(|p| p.resolve > 0)?;
    let size = (stage.size.x / 1280.).clamp(0.85, 1.08) * 14.;
    let line = |text, color| DialogText {
        text,
        size,
        color,
        bold: true,
    };
    let stats: Vec<_> = [
        ("battle-compact-shield", other.state.shield),
        ("battle-compact-weak", other.state.weak),
        ("battle-compact-attack", other.state.power),
        ("battle-compact-grit", other.state.growth),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0)
    .map(|(key, n)| tr(msg(key).arg("n", n)))
    .collect();
    Some(Companion {
        name: line(
            format!("{name}  {}/{}", other.resolve, other.initial_resolve),
            TEXT,
        ),
        note: (!stats.is_empty()).then(|| line(stats.join(" · "), GOLD)),
        life: other.resolve as f32 / other.initial_resolve as f32,
        figure: stage.companion_rect(),
        control,
    })
}

/// Has one of two just been beaten? The fight itself goes on.
pub(crate) fn one_down(play: &ht_battle::PlayedCard) -> bool {
    play.after.resolve <= 0 && play.after.partner.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_battle::{Card, CardKind, Side, Trick};

    fn pair(id: &str) -> (Arc<GameData>, Game) {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let game = Game::practice_battle(data.clone(), 7, id).unwrap();
        (data, game)
    }

    #[test]
    fn every_trick_has_a_line_for_both_sides() {
        let (data, _) = pair("landlord+politician");
        for pair in &data.pairs.as_ref().unwrap().pairs {
            let game = Game::practice_battle(data.clone(), 7, &pair.id()).unwrap();
            let Phase::Encounter(enc) = &game.phase else {
                panic!()
            };
            let mut fight = enc.fight.clone();
            assert_eq!(fight.trick, Trick::None);
            let shielded = ht_core::message::battle_trick(&fight).unwrap().english();
            fight.aim();
            let helper = ht_core::message::battle_trick(&fight).unwrap().english();
            assert_ne!(shielded, helper);
            assert!(!shielded.contains('⟦') && !helper.contains('⟦'));
        }
    }

    #[test]
    fn a_beaten_enemy_leaves_the_stage_to_the_other_one() {
        let (data, game) = pair("landlord+politician");
        let Phase::Encounter(enc) = &game.phase else {
            panic!()
        };
        let mut fight = enc.fight.clone();
        assert_eq!(Cast::of(&fight, &data).behind.as_deref(), Some("politician"));
        fight.resolve = 1;
        fight.enemy_state.shield = 0;
        let play = fight
            .play_recorded(Side::Player, Card::new(CardKind::Attack, 5))
            .unwrap();
        assert!(one_down(&play));
        let (first, second) = play.after.replies(play.after.plan.clone());
        assert!(first.is_empty() && !second.is_empty());
        let line = second_plan(&play.after, &second, "Councillor", |m| m.english()).unwrap();
        assert!(line.starts_with("Councillor:  "), "{line}");
        fight.promote();
        // Still at the landlord's.
        let cast = Cast {
            front: "politician".into(),
            behind: None,
            place: "landlord".into(),
        };
        assert_eq!(Cast::of(&fight, &data), cast);
    }
}
