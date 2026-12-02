use super::{
    Action, ActionButton, Phase, Session,
    ui::{self, RouteFonts, Ui},
};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use ht_battle::{Card, CardKind};
use ht_battle_view::{BattleDialog, BattleView, Dialog, DialogControl, DialogText};
use ht_dice_view::{DiceRoller, DiceScene};
use ht_routes::{Battle, Run};

pub(super) fn describe(
    session: Res<Session>,
    fonts: Res<RouteFonts>,
    window: Single<&Window>,
    mut dialog: ResMut<BattleDialog>,
    mut view: ResMut<BattleView>,
    mut last: Local<Option<(u64, Vec2)>>,
) {
    let size = Vec2::new(window.width(), window.height());
    if *last == Some((session.revision, size)) {
        return;
    }
    *last = Some((session.revision, size));
    let Some(run) = session.play() else { return };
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
    let line = |text, size, color, bold| DialogText {
        text,
        size,
        color,
        bold,
    };
    let mut intent = vec![line(
        format!(
            "Enemy reply · {} damage before shield",
            battle.incoming_damage(&run.data)
        ),
        15.,
        ui::GOLD,
        true,
    )];
    for id in &battle.intents {
        let move_card = &run.data.enemy_cards[id];
        intent.push(line(
            format!("{} · {}", move_card.name, effect(move_card.battle)),
            12.,
            ui::PAPER,
            false,
        ));
    }
    dialog.0 = Some(Dialog {
        revision: session.revision,
        in_scene: false,
        left: 18.,
        top: 78.,
        width: 345.,
        max_height: (size.y - 270.).max(180.),
        regular: fonts.regular.clone(),
        bold: fonts.bold.clone(),
        accent: ui::GOLD,
        heading: vec![
            line(fight.enemy.clone(), 24., ui::PAPER, true),
            line(
                format!(
                    "Resolve {}  ·  Shield {}  ·  Attack +{}",
                    fight.resolve, fight.enemy_state.shield, fight.enemy_state.power
                ),
                13.,
                ui::PAPER,
                false,
            ),
        ],
        intent,
        details: vec![
            line(
                format!(
                    "Composure {}  ·  Shield {}  ·  Attack +{}",
                    fight.patience,
                    fight.player_state.shield,
                    fight.player_state.power + fight.player_state.temporary
                ),
                14.,
                ui::PAPER,
                true,
            ),
            line(
                if fight.rolled {
                    format!(
                        "Round {} · {} card plays left",
                        fight.round, fight.cards_left
                    )
                } else {
                    format!("Round {} · Roll for your card allowance", fight.round)
                },
                13.,
                ui::GOLD,
                true,
            ),
        ],
        controls: vec![if fight.rolled {
            DialogControl {
                action: 1,
                label: "End turn".into(),
                enabled: true,
            }
        } else {
            DialogControl {
                action: 0,
                label: "Roll D4".into(),
                enabled: true,
            }
        }],
        footer: session
            .recent
            .iter()
            .rev()
            .take(2)
            .rev()
            .map(|message| line(message.clone(), 12., ui::MUTED, false))
            .collect(),
    });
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
    let layout = crate::cards::fan_layout(size);
    let fonts = crate::state::Fonts {
        regular: ui.fonts.regular.clone(),
        bold: ui.fonts.bold.clone(),
    };
    root.spawn((Node::default(), GlobalZIndex(10), Pickable::IGNORE))
        .with_children(|row| {
            for (index, id) in battle.hand.iter().enumerate() {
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
                    crate::cards::fan_card_node(pose.left, pose.top, 2.),
                    BackgroundColor(if battle.fight.cards_left > 0 {
                        crate::palette::CARD_FACE
                    } else {
                        Color::srgb(0.80, 0.78, 0.73)
                    }),
                    BorderColor::all(ui::BORDER),
                    pose.transform,
                    ZIndex(index as i32),
                    Hovered::default(),
                    CardTween { key, left, top },
                    FanCard {
                        rest,
                        hover: crate::cards::fan_hover(angle),
                        z: index as i32,
                        hovered: false,
                    },
                ));
                if battle.fight.cards_left > 0 {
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
                        run.card(id),
                        |_| {},
                    )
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

fn effect(card: Card) -> String {
    let amount = card.power;
    match card.kind {
        CardKind::Attack => format!("{amount} damage"),
        CardKind::Defense => format!("{amount} shield"),
        CardKind::PowerTrip => format!("+{amount} attack per future round"),
        CardKind::WebSearch => format!("+{amount} attack this turn"),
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
