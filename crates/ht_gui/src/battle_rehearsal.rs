//! Hold Shift to try an ordered set of cards. Only snapshots live here.
//! The real hand never moves, so every number refers to the original slot.
use crate::{
    battle_combo::{Hint, Slot, next_hints},
    battle_feedback::BattlePlayback,
    battle_options::BattleOptions,
    prelude::*,
};
use ht_battle::{Card, Fight, PlayedCard, Side};
use ht_battle_view::BattleDialog;

pub(crate) const VIOLET: Color = Color::srgb(0.82, 0.67, 1.);

#[derive(Default)]
pub(crate) struct Rehearsal {
    steps: Vec<(usize, PlayedCard)>,
    choices: Vec<(usize, Hint)>,
}

impl Rehearsal {
    pub fn last(&self) -> Option<&PlayedCard> {
        self.steps.last().map(|(_, play)| play)
    }

    pub fn finished(&self) -> bool {
        self.last()
            .is_some_and(|play| play.after.cards_left == 0 || play.after.resolve == 0)
    }

    pub fn number(&self, slot: usize) -> Option<usize> {
        self.steps
            .iter()
            .position(|(i, _)| *i == slot)
            .map(|i| i + 1)
    }

    pub fn hint(&self, slot: usize) -> Option<Hint> {
        self.number(slot).map(Hint::Step).or_else(|| {
            self.choices
                .iter()
                .find(|(i, _)| *i == slot)
                .map(|(_, hint)| *hint)
        })
    }

    /// Keep a planned attack at the power it had when played, even after it
    /// consumed the shield, files or chain that made it stronger.
    pub fn before(&self, slot: usize) -> Option<&Fight> {
        if let Some((_, play)) = self.steps.iter().find(|(i, _)| *i == slot) {
            return Some(&play.before);
        }
        let next = &self.last()?.after;
        (!self.finished() && slot >= next.locked_slots()).then_some(next)
    }

    fn append(&mut self, live: &Fight, slot: usize, card: Card) {
        if self.number(slot).is_some() || slot < live.locked_slots() {
            return;
        }
        let before = self.last().map_or(live, |play| &play.after);
        if let Ok(play) = before.clone().play_recorded(Side::Player, card) {
            self.steps.push((slot, play));
        }
    }
}

pub(crate) fn input(
    mut playback: ResMut<BattlePlayback>,
    options: Res<BattleOptions>,
    dialog: Res<BattleDialog>,
    keys: Res<ButtonInput<KeyCode>>,
    mut presses: MessageReader<PointerPress>,
    slots: Query<&Slot>,
    parents: Query<&ChildOf>,
    piles: Option<Res<PileBrowser>>,
    chooser: Option<Res<RunChooser>>,
    presentation: Option<Res<Presentation>>,
    dice: Option<Res<DiceRoller>>,
) {
    let available = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
        && !options.block_input
        && !playback.busy()
        && !piles.is_some_and(|p| p.open.is_some())
        && !chooser.is_some_and(|c| c.open)
        && !presentation.is_some_and(|p| p.busy())
        && !dice.is_some_and(|d| d.busy())
        && dialog.0.as_ref().is_some_and(|d| d.scene.is_some());
    let BattlePlayback {
        motion, rehearsal, ..
    } = &mut *playback;
    let Some(live) = motion.opening.as_ref().filter(|_| available) else {
        *rehearsal = None;
        presses.clear();
        return;
    };
    let plan = rehearsal.get_or_insert_default();
    let previous = plan.steps.len();
    let clicked = presses
        .read()
        .filter(|e| e.button == PointerButton::Primary)
        .find_map(|e| slots.get(find_up(e.entity, &slots, &parents)?).ok());
    if keys.just_pressed(KeyCode::Escape) {
        plan.steps.clear();
    } else if keys.just_pressed(KeyCode::Backspace) {
        plan.steps.pop();
    } else if let Some(slot) = clicked.or_else(|| {
        let i = hand_digit(&keys)?;
        slots.iter().find(|s| s.index == i)
    }) {
        plan.append(live, slot.index, slot.card);
    }
    if plan.steps.len() != previous {
        plan.choices = next_hints(plan, slots.iter());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_view::{BattleFrame, fight_dialog};
    use ht_battle::{CardKind::*, Passive, Twist};

    fn opening() -> (Fight, Card, Card) {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut live = Fight::start("test", 14, 12, vec!["read_my_book".into()], &mut rng);
        live.prepare_round(&mut rng);
        let mut guard = Card::new(Defense, 3);
        guard.twist = Twist::File;
        let mut cash = Card::new(CashIn, 2);
        cash.twist = Twist::Appeal;
        (live, guard, cash)
    }

    fn preview(live: &Fight, plan: &Rehearsal) -> ht_battle_view::Dialog {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        fight_dialog(
            live,
            &["read_my_book".into()],
            &data,
            14,
            "Test".into(),
            BattleFrame::Rehearsing(plan),
            &Fonts {
                regular: default(),
                bold: default(),
            },
            Vec2::new(1280., 800.),
            36.,
            0,
            vec![],
            None,
            |m| m.english(),
        )
    }

    #[test]
    fn actual_spend_and_reply_depend_on_card_order() {
        let (live, guard, cash) = opening();
        let mut plan = Rehearsal::default();
        plan.append(&live, 0, guard);
        plan.append(&live, 0, guard);
        plan.append(&live, 1, guard);
        plan.append(&live, 2, cash);
        assert_eq!(plan.number(1), Some(2));
        let win = preview(&live, &plan);
        assert!(win.intent[0].text.contains("NO REPLY"));
        assert_eq!(win.intent[1].text, "Spend 6 shield + 2 files → +10 attack");
        assert_eq!(win.meters, Some([1., 1.]));
        let hud = win.scene.unwrap();
        assert_eq!(hud.actions, 0);
        assert_eq!(hud.projected_loss, [0., 1.]);

        let mut other = Rehearsal::default();
        other.append(&live, 0, guard);
        other.append(&live, 2, cash);
        other.append(&live, 1, guard);
        let hud = preview(&live, &other).scene.unwrap();
        assert_eq!(hud.projected_loss, [1. / 12., 8. / 14.]);
        assert_eq!(hud.projected_shield, Some(3));
        assert_eq!(live, opening().0);
    }

    #[test]
    fn impound_dice_and_knockouts_limit_the_plan() {
        let (mut live, guard, _) = opening();
        live.passive = Passive::Impound;
        live.round = 2;
        for actions in 1..=4 {
            live.cards_left = actions;
            let mut plan = Rehearsal::default();
            for i in 0..6 {
                plan.append(&live, i, guard);
            }
            assert_eq!(plan.number(0), None);
            assert_eq!(plan.number(1), Some(1));
            assert_eq!(plan.steps.len(), actions as usize);
        }
        let mut plan = Rehearsal::default();
        plan.append(&live, 1, Card::new(Attack, 14));
        plan.append(&live, 2, guard);
        assert_eq!(plan.number(2), None);
        assert_eq!(plan.last().unwrap().after.cards_left, 3);
    }

    #[test]
    fn fan_reprices_both_labels_and_keeps_the_power_of_played_cards() {
        use KeyCode::*;
        use ht_battle_view::ReducedMotion;
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::practice_battle(data, 122, "politician").unwrap();
        game.hand = [
            "polite_excuse",
            "cry_a_little",
            "show_student_card",
            "ask_nicely",
            "deep_breath",
        ]
        .map(String::from)
        .to_vec();
        let Phase::Encounter(enc) = &game.phase else {
            unreachable!()
        };
        let mut playback = BattlePlayback::default();
        playback.motion.remember(&enc.fight, &enc.enemy_plan, 14);
        let mut app = App::new();
        app.insert_resource(playback)
            .init_resource::<BattleOptions>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<bevy_fluent::Localization>()
            .init_resource::<Time>()
            .insert_resource(ReducedMotion(true))
            .insert_resource(BattleDialog(Some(preview(
                &enc.fight,
                &Rehearsal::default(),
            ))))
            .add_message::<PointerPress>()
            .add_systems(Update, input)
            .add_systems(
                PostUpdate,
                (
                    refresh_rehearsal,
                    translate_text,
                    crate::battle_combo::highlight,
                )
                    .chain(),
            );
        let state = crate::playtest::state_for(game);
        app.world_mut()
            .commands()
            .spawn(Node::default())
            .with_children(|row| {
                hand_fan(
                    row,
                    &Fonts {
                        regular: default(),
                        bold: default(),
                    },
                    &state,
                    Vec2::new(960., 700.),
                    &CardPoses::default(),
                    None,
                );
            });
        app.world_mut().flush();
        let mut check = |key: Option<KeyCode>, wanted: &[&str], absent: &[&str]| {
            let mut keys = ButtonInput::default();
            if let Some(key) = key {
                keys.press(ShiftLeft);
                keys.press(key);
            }
            app.insert_resource(keys).update();
            let world = app.world_mut();
            let visible = world
                .query::<(&Text, &Node)>()
                .iter(world)
                .filter(|(_, node)| node.display != Display::None)
                .map(|(text, _)| text.0.as_str())
                .collect::<Vec<_>>();
            for label in wanted {
                assert!(visible.contains(label), "missing {label} in {visible:?}");
            }
            for label in absent {
                assert!(!visible.contains(label), "stale {label} in {visible:?}");
            }
        };
        check(
            Some(Digit1),
            &["#1", "8", "8 damage · Spend shield", "2+1", "2 + 1 damage"],
            &["KO"],
        );
        check(
            Some(Digit2),
            &["#2", "14", "14 damage · Spend shield", "3+1", "KO"],
            &["8"],
        );
        check(
            Some(Digit3),
            &["#3", "14", "14 damage · Spend shield"],
            &["KO"],
        );
        check(Some(Backspace), &["KO", "14"], &["#3"]);
        check(Some(Backspace), &["8", "2+1"], &["KO", "#2"]);
        check(Some(Digit3), &["8", "1+1"], &["2+1"]);
        check(Some(Digit2), &["8", "#3"], &["14"]);
        check(
            None,
            &["2 damage · Spend shield", "1+1"],
            &["8", "#1", "#2", "#3", "KO"],
        );
    }

    #[test]
    fn shift_accepts_clicks_and_digits_undoes_and_discards_on_release() {
        use crate::battle_combo::{follow_ups, slot};
        let (mut live, guard, cash) = opening();
        live.patience = 3;
        let mut app = App::new();
        app.init_resource::<BattlePlayback>()
            .init_resource::<BattleOptions>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(BattleDialog(Some(preview(&live, &Rehearsal::default()))))
            .add_message::<PointerPress>()
            .add_systems(Update, input);
        app.world_mut()
            .resource_mut::<BattlePlayback>()
            .motion
            .remember(&live, &[], 14);
        let mut hints = follow_ups(&live, &[guard, cash], &[Card::new(Attack, 4)]).into_iter();
        let first = app
            .world_mut()
            .spawn(slot(hints.next().unwrap(), 0, guard, false))
            .id();
        app.world_mut()
            .spawn(slot(hints.next().unwrap(), 1, cash, false));
        let step = |app: &mut App, key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(KeyCode::ShiftRight);
            keys.press(key);
            app.update();
            app.world()
                .resource::<BattlePlayback>()
                .rehearsal
                .as_ref()
                .unwrap()
                .steps
                .len()
        };
        let hint = |app: &App, slot| {
            app.world()
                .resource::<BattlePlayback>()
                .rehearsal
                .as_ref()
                .unwrap()
                .hint(slot)
        };
        app.world_mut().write_message(test_press(first));
        assert_eq!(step(&mut app, KeyCode::ShiftRight), 1);
        assert_eq!(hint(&app, 1), Some(Hint::Exposed));
        assert_eq!(step(&mut app, KeyCode::Digit2), 2);
        assert_eq!(hint(&app, 1), Some(Hint::Step(2)));
        assert_eq!(step(&mut app, KeyCode::Backspace), 1);
        assert_eq!(hint(&app, 1), Some(Hint::Exposed));
        assert_eq!(step(&mut app, KeyCode::Escape), 0);
        assert_eq!(step(&mut app, KeyCode::Digit2), 1);
        assert_eq!(hint(&app, 0), Some(Hint::Survive(2)));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
        let playback = app.world().resource::<BattlePlayback>();
        assert!(playback.rehearsal.is_none());
        assert_eq!(playback.motion.opening.as_ref(), Some(&live));
    }
}
