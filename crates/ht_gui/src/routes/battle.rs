use super::{
    Action, ActionButton, Phase, Session,
    ui::{self, RouteFonts, Ui},
};
use crate::battle_feedback::BattlePlayback;
use crate::battle_view::BattleFrame;
use crate::localization::msg;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use ht_battle_view::{BattleDialog, BattleView, DialogControl};
use ht_dice_view::DiceRoller;
use ht_routes::{Battle, Run};

pub(super) fn advance(
    time: Res<Time>,
    options: Res<crate::battle_options::BattleOptions>,
    reduced: Option<Res<ht_battle_view::ReducedMotion>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut playback: ResMut<BattlePlayback>,
    mut impacts: MessageWriter<ht_battle_view::BattleImpact>,
) {
    if options.open {
        return;
    }
    if playback.ending.is_some() {
        playback.advance_ending(time.delta_secs(), options.timing, Some(&keys));
        return;
    }
    // The rules may already have moved on to travel or graduation.
    // Wait until the last recorded contact has finished playing.
    let standing = playback
        .motion
        .active()
        .map(|clip| clip.play.after.standing());
    playback.motion.advance(
        time.delta_secs(),
        options.timing,
        reduced.is_some_and(|r| r.0),
        Some(&keys),
        |m| m.english(),
        &mut impacts,
    );
    if !playback.motion.busy() {
        use ht_core::game::EncounterResult;
        let result = match standing {
            Some(ht_battle::Standing::Won) => EncounterResult::Won,
            Some(ht_battle::Standing::Lost) => EncounterResult::Lost,
            _ => return,
        };
        let Some(art) = playback.enemy.as_deref() else {
            return;
        };
        let role = match art {
            "sabotaging_colleague" => "flatmate",
            "housing_office" => "hostel",
            "landlord" => "hotel",
            _ => art,
        }
        .to_owned();
        playback.start_ending(result, &role);
    }
}

pub(super) fn describe(
    session: Res<Session>,
    presentation: Res<crate::dice_presentation::Presentation>,
    roller: Res<DiceRoller>,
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
    theme.viewport = size;
    theme.top = 62.;
    if playback.busy()
        && let Some(enemy) = &playback.enemy
    {
        view.stage = Some(crate::battle_view::stage_for(
            enemy,
            theme.top,
            Vec2::new(size.x, (size.y - theme.top).max(1.)),
        ));
    }
    if playback.ending.is_some() {
        dialog.0 = None;
        return;
    }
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
    if playback.enemy.as_deref() != Some(battle.art_key) {
        playback.enemy = Some(battle.art_key.into());
    }
    view.stage = Some(crate::battle_view::stage_for(
        battle.art_key,
        62.,
        Vec2::new(size.x, (size.y - 62.).max(1.)),
    ));
    let fight = &battle.fight;
    theme.font = fonts.bold.clone();
    playback
        .motion
        .remember(fight, &battle.intents, battle.initial_resolve);
    let mut buttons = vec![];
    if !fight.opening_locked {
        buttons.push(DialogControl {
            place: ht_battle_view::ControlPlace::Hand,
            icon: Some(crate::battle_view::DIE.into()),
            key: None,
            action: 0,
            label: msg("battle-roll-d4").english(),
            hint: Some(msg("battle-d4-odds").english()),
            enabled: true,
        });
    }
    buttons.push(DialogControl {
        place: default(),
        icon: None,
        key: None,
        action: 1,
        label: "End turn".into(),
        hint: None,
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
        BattleFrame::hand(
            candidate,
            Some(&playback),
            Some(&presentation),
            Some(&roller),
        ),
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
                    crate::cards::render_card(
                        face,
                        &fonts,
                        &run.data.cards[id],
                        moves[index],
                        crate::cards::CardView::Battle(&battle.fight.player_state, layout.card_width),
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
