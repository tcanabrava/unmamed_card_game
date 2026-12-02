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

pub(super) fn cards(root: &mut ChildSpawnerCommands, ui: &Ui, run: &Run, battle: &Battle) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(16.),
            right: Val::Px(16.),
            bottom: Val::Px(16.),
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(8.),
            ..default()
        },
        GlobalZIndex(10),
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        for (index, id) in battle.hand.iter().enumerate() {
            let card = run.card(id);
            let (suit, ink) = match card.kind {
                CardKind::Attack => ("♠", Color::srgb(0.63, 0.13, 0.16)),
                CardKind::Defense => ("♣", Color::srgb(0.10, 0.28, 0.23)),
                CardKind::PowerTrip => ("♦", Color::srgb(0.58, 0.28, 0.12)),
                CardKind::WebSearch => ("♥", Color::srgb(0.20, 0.29, 0.52)),
            };
            let playable = battle.fight.cards_left > 0;
            let mut item = row.spawn((
                Node {
                    width: Val::Percent(19.),
                    max_width: Val::Px(215.),
                    height: Val::Px(154.),
                    border: UiRect::all(Val::Px(2.)),
                    border_radius: BorderRadius::all(Val::Px(7.)),
                    ..default()
                },
                BackgroundColor(if playable {
                    ui::PAPER
                } else {
                    Color::srgb(0.63, 0.66, 0.63)
                }),
                BorderColor::all(ui::BORDER),
            ));
            if playable {
                item.insert((
                    Hovered::default(),
                    Pickable::default(),
                    ActionButton {
                        action: Action::Card(index),
                        revision: ui.revision,
                    },
                ));
            }
            item.with_children(|face| {
                ht_cards_view::card_face(
                    face,
                    suit,
                    &card.power.to_string(),
                    ink,
                    |corner, text, size, color| ui.label(corner, text, size, color, true),
                    |body| {
                        ui.label(body, &run.data.cards[id].name, 15., ink, true);
                        ui.label(body, effect(card), 13., ink, false);
                    },
                );
            });
        }
    });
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
