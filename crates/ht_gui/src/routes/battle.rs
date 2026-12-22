use super::{
    Action, ActionButton, Phase, Session,
    ui::{self, RouteFonts, Ui},
};
use crate::battle_feedback::BattlePlayback;
use crate::battle_view::BattleFrame;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use ht_battle_view::{BattleDialog, BattleView, DialogControl};
use ht_dice_view::{DiceRoller, DiceScene};
use ht_routes::{Battle, Run};

pub(super) fn advance(
    time: Res<Time>,
    options: Res<crate::battle_options::BattleOptions>,
    reduced: Option<Res<ht_battle_view::ReducedMotion>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut playback: ResMut<BattlePlayback>,
    mut impacts: MessageWriter<ht_battle_view::BattleImpact>,
) {
    if !options.open {
        playback.motion.advance(
            time.delta_secs(),
            options.timing,
            reduced.is_some_and(|r| r.0),
            Some(&keys),
            |m| m.english(),
            &mut impacts,
        );
    }
}

pub(super) fn describe(
    session: Res<Session>,
    fonts: Res<RouteFonts>,
    window: Single<&Window>,
    mut dialog: ResMut<BattleDialog>,
    mut view: ResMut<BattleView>,
    mut playback: ResMut<BattlePlayback>,
    mut theme: ResMut<ht_battle_view::FeedbackTheme>,
    hand: Query<(&Hovered, &ActionButton), With<ht_cards_view::animation::FanCard>>,
) {
    let size = Vec2::new(window.width(), window.height());
    let Some(run) = session.play() else {
        view.stage = None;
        dialog.0 = None;
        return;
    };
    let fonts = crate::state::Fonts {
        regular: fonts.regular.clone(),
        bold: fonts.bold.clone(),
    };
    if let Some(clip) = playback.motion.active() {
        let before = &clip.play.before;
        dialog.0 = Some(crate::battle_view::fight_dialog(
            before,
            &playback.motion.plan,
            &run.data,
            playback.motion.max_enemy,
            before.enemy.clone(),
            BattleFrame::Playing(&playback.motion),
            &fonts,
            size,
            62.,
            session.revision,
            vec![],
            None,
            |t| t.english(),
        ));
        return;
    }
    let Phase::Battle(battle) = &run.phase else {
        dialog.0 = None;
        view.stage = None;
        return;
    };
    view.stage = Some(crate::battle_view::stage_for(
        battle.art_key,
        62.,
        Vec2::new(size.x, (size.y - 62.).max(1.)),
    ));
    let fight = &battle.fight;
    theme.font = fonts.bold.clone();
    theme.viewport = size;
    theme.top = 62.;
    playback
        .motion
        .remember(fight, &battle.intents, battle.initial_resolve);
    let mut buttons = vec![];
    if !fight.opening_locked {
        buttons.push(DialogControl {
            action: 0,
            label: "Risk D4 (1–4)".into(),
            enabled: true,
        });
    }
    buttons.push(DialogControl {
        action: 1,
        label: "End turn".into(),
        enabled: true,
    });
    let candidate = hand.iter().find_map(|(hover, button)| match button.action {
        Action::Card(index) if hover.get() && button.revision == session.revision => {
            battle.hand.get(index).map(|id| run.card(id))
        }
        _ => None,
    });
    dialog.0 = Some(crate::battle_view::fight_dialog(
        fight,
        &battle.intents,
        &run.data,
        battle.initial_resolve,
        fight.enemy.clone(),
        playback
            .rehearsal
            .as_ref()
            .map_or(BattleFrame::Hand(candidate), BattleFrame::Rehearsing),
        &fonts,
        size,
        62.,
        session.revision,
        buttons,
        Some(1),
        |t| t.english(),
    ));
}

pub(super) fn cards(
    root: &mut ChildSpawnerCommands,
    ui: &Ui,
    run: &Run,
    battle: &Battle,
    size: Vec2,
    poses: &ht_cards_view::animation::CardPoses,
) {
    use ht_cards_view::animation::{CardPose, CardTween, FanCard};

    let fonts = crate::state::Fonts {
        regular: ui.fonts.regular.clone(),
        bold: ui.fonts.bold.clone(),
    };
    let layout = crate::cards::combat_fan(size);
    let moves: Vec<_> = battle.hand.iter().map(|id| run.card(id)).collect();
    let plan: Vec<_> = battle
        .intents
        .iter()
        .map(|id| run.data.enemy_cards[id].battle)
        .collect();
    let hints = crate::battle_combo::follow_ups(&battle.fight, &moves, &plan);
    root.spawn((Node::default(), GlobalZIndex(10), Pickable::IGNORE))
        .with_children(|row| {
            for (index, (id, row_hints)) in battle.hand.iter().zip(hints).enumerate() {
                let (left, top, angle) = layout.position(index, battle.hand.len());
                let rest = UiTransform::from_rotation(Rot2::radians(angle));
                let key = format!(
                    "{}:{id}:{}",
                    run.visited,
                    battle.hand[..index]
                        .iter()
                        .filter(|other| *other == id)
                        .count()
                );
                let pose = poses.0.get(&key).copied().unwrap_or(CardPose {
                    left,
                    top: size.y + 40.,
                    transform: rest,
                });
                let mut item = row.spawn((
                    crate::cards::combat_node(&layout, pose.left, pose.top, 2.),
                    BackgroundColor(if battle.fight.cards_left > 0 {
                        crate::palette::CARD_FACE
                    } else {
                        Color::srgb(0.80, 0.78, 0.73)
                    }),
                    BorderColor::all(ui::BORDER),
                    crate::battle_combo::slot(row_hints, index, moves[index], false),
                    pose.transform,
                    ZIndex(index as i32),
                    Hovered::default(),
                    CardTween { key, left, top },
                    FanCard {
                        rest,
                        hover: crate::cards::combat_focus(false),
                        z: index as i32,
                        hovered: false,
                    },
                ));
                if battle.fight.cards_left > 0 && index >= battle.fight.locked_slots() {
                    item.insert(ActionButton {
                        action: Action::Card(index),
                        revision: ui.revision,
                    });
                }
                item.with_children(|face| {
                    crate::cards::combat_face(
                        face,
                        &fonts,
                        &run.data.cards[id],
                        moves[index],
                        Some((&battle.fight.player_state, layout.card_width)),
                        |row| crate::battle_combo::badge(row, &fonts, index, layout.card_width),
                    );
                    if index < battle.fight.locked_slots() {
                        crate::cards::held_overlay(face, &fonts);
                    }
                });
            }
        });
}

pub(super) fn hover_cards(
    mut cards: Query<
        (
            &Hovered,
            &mut ht_cards_view::animation::FanCard,
            &mut ZIndex,
        ),
        Changed<Hovered>,
    >,
) {
    for (hover, mut card, mut z) in &mut cards {
        card.hovered = hover.get();
        z.0 = if card.hovered { 1000 } else { card.z };
    }
}

#[derive(Component)]
pub(super) struct RollImage;

pub(super) fn show_roll(
    mut commands: Commands,
    roller: Res<DiceRoller>,
    image: Res<DiceScene>,
    current: Query<Entity, With<RollImage>>,
) {
    if roller.busy() && current.is_empty() {
        commands.spawn((
            RollImage,
            GlobalZIndex(11),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(78.),
                right: Val::Px(18.),
                width: Val::Px(150.),
                height: Val::Px(150.),
                ..default()
            },
            ImageNode::new(image.image.clone()),
            Pickable::IGNORE,
        ));
    } else if !roller.busy() {
        for entity in &current {
            commands.entity(entity).despawn();
        }
    }
}
