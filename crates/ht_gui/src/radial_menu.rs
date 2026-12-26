//! Place actions anchored to map geometry, with the same legality as keyboard actions.
use crate::prelude::*;

pub(crate) struct PlaceMenuPlugin;
impl Plugin for PlaceMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (rebuild, header_hints).in_set(UiStage::MapOverlays))
            .add_systems(
                PostUpdate,
                position
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::ui::UiSystems::Layout),
            );
    }
}
#[derive(Component)]
struct PlaceMenu {
    point: Vec3,
}
#[derive(Component)]
pub(crate) struct HeaderHint(pub UiText);
#[derive(Component)]
struct ActionHint(UiText);

fn rebuild(
    mut commands: Commands,
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    motion: Res<TravelMotion>,
    playback: Res<crate::battle_feedback::BattlePlayback>,
    fonts: Option<Res<Fonts>>,
    roots: Query<Entity, With<PlaceMenu>>,
    mut previous: Local<String>,
) {
    let Some(fonts) = fonts else {
        return;
    };
    let game = &state.game;
    let id = if !playback.busy()
        && matches!(game.phase, Phase::Bus | Phase::Move { .. } | Phase::Node)
    {
        state
            .inspected
            .as_deref()
            .or_else(|| matches!(game.phase, Phase::Node).then_some(game.position.as_str()))
    } else {
        None
    };
    let key = format!(
        "{:?}",
        (
            id,
            &game.phase,
            &game.student,
            game.round,
            game.seed,
            game.map_index,
            exploration.revision,
            motion.busy(),
            terrain.navigation_height
        )
    );
    if *previous == key {
        return;
    }
    *previous = key;
    for root in &roots {
        commands.entity(root).despawn();
    }
    if motion.busy() {
        return;
    }
    let Some(node) = id.and_then(|id| game.map().node(id)) else {
        return;
    };
    let choices: Vec<(UiText, Option<UiAction>)> =
        if matches!(game.phase, Phase::Node) && node.id == game.position {
            game.node_options()
                .iter()
                .enumerate()
                .filter(|(_, option)| !matches!(option.kind, ht_core::game::NodeOptionKind::Leave))
                .map(|(i, option)| {
                    (
                        msg("numbered-choice")
                            .arg("number", i + 1)
                            .arg("choice", if matches!(option.kind, ht_core::game::NodeOptionKind::Exit) {
                                game.exit_label()
                            } else { node_option_text(game, option) }),
                        option.available.then_some(UiAction::NodeOption(i)),
                    )
                })
                .collect()
        } else {
            vec![
                (
                    msg("ui-travel-here"),
                    game.destinations()
                        .iter()
                        .any(|(id, _)| id == &node.id)
                        .then(|| UiAction::Travel(node.id.clone())),
                ),

            ]
        };
    let point = map_point(node, &terrain).extend(
        node.building
            .as_ref()
            .map_or(terrain.navigation_height.max(MAP_HEIGHT) + 1., |b| {
                b.roof_z + 7.
            }),
    );
    commands
        .spawn((
            PlaceMenu { point },
            UiTransform::IDENTITY,
            GlobalZIndex(18),
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(432.),
                height: Val::Px(400.),
                ..default()
            },
        ))
        .with_children(|root| {
            let recommended = recommended_option(game);
            let traveling = !(matches!(game.phase, Phase::Node) && node.id == game.position);
            for (i, (label, action)) in choices.iter().enumerate() {
                let offset = choice_offset(i, choices.len());
                // The one travel button is wider: it also carries its price.
                let size = if traveling { TRAVEL_SIZE } else { CHOICE_SIZE };
                root.spawn((
                    MapUiBlocker,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(216. + offset.x - size.x * 0.5),
                        top: Val::Px(200. + offset.y - size.y * 0.5),
                        width: Val::Px(size.x),
                        height: Val::Px(size.y),
                        ..default()
                    },
                ))
                .with_children(|slot| {
                    let enabled = action.is_some();
                    let call = traveling && enabled;
                    let best = !traveling && recommended == Some(i);
                    let fill = if call { GOLD } else if best { PAPER_HOVER } else if enabled { CARD_FACE } else { PAPER_BUTTON };
                    let mut choice = slot.spawn((
                        Node {
                            width: Val::Percent(100.),
                            height: Val::Percent(100.),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(3.),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(Val::Px(10.), Val::Px(6.)),
                            border: UiRect::all(Val::Px(2.)),
                            border_radius: BorderRadius::all(Val::Px(8.)),
                            ..default()
                        },
                        BackgroundColor(fill),
                        BorderColor::all(if enabled { INK } else { PENCIL }),
                        // A hard shadow, like a card lying on the map.
                        BoxShadow::new(Color::srgba(0., 0., 0., 0.55), px(0.), px(4.), px(0.), px(0.)),
                    ));
                    let ink = if enabled { INK } else { PENCIL };
                    let centered = TextLayout::new(Justify::Center, bevy::text::LineBreak::WordBoundary);
                    if traveling {
                        let (mut title, detail) = travel_words(game, &node.id);
                        if enabled && node.id != game.position {
                            title = msg("ui-travel-here-key");
                        }
                        let place = place_name(game, &node.id);
                        if enabled {
                            choice.with_child((bold(&fonts, title, 16., ink), centered));
                            choice.with_child((text(&fonts, place, 12., ink), centered));
                        } else {
                            choice.with_child((bold(&fonts, place, 13., INK), centered));
                        }
                        choice.with_child((bold(&fonts, detail, 12., ink), centered));
                    } else {
                        choice.with_child((bold(&fonts, label.clone(), 12., ink), centered));
                    }
                    if matches!(game.phase, Phase::Node) && node.id == game.position {
                        choice.insert((
                            ActionHint(option_details(game, i)),
                            bevy::picking::hover::Hovered::default(),
                        ));
                    } else {
                        let mut details = vec![travel_status(&game.phase, node.id == game.position,
                            game.travel_distances().contains_key(&node.id))];
                        if game.travel_distances().contains_key(&node.id) {
                            details.push(journey_text(game, &node.id));
                        }
                        choice.insert((ActionHint(ht_core::message::sentences(details)), bevy::picking::hover::Hovered::default()));
                    }

                    if let Some(action) = action {
                        choice.insert((
                            action.clone(),
                            Hoverable {
                                base: fill,
                                hover: if call || best { Color::srgb(1., 0.92, 0.55) } else { PAPER_HOVER },
                            },
                        ));
                    }
                });
            }
        });
}

const TRAVEL_SIZE: Vec2 = Vec2::new(236., 74.);
const CHOICE_SIZE: Vec2 = Vec2::new(136., 58.);

/// The travel button's title, and its price or why it cannot be used now.
pub(crate) fn travel_words(game: &Game, to: &str) -> (UiText, UiText) {
    if to == game.position && matches!(game.phase, Phase::Move { .. }) {
        return (msg("ui-stay-here"), msg("travel-stay"));
    }
    let cost = game.travel_distances().get(to).copied();
    let detail = match (&game.phase, cost) {
        (Phase::Move { steps }, Some(cost)) if cost > *steps => {
            msg("travel-too-far").arg("cost", cost).arg("steps", *steps)
        }
        (Phase::Move { steps }, Some(cost)) if to != game.position => {
            msg("travel-cost").arg("cost", cost).arg("steps", *steps)
        }
        (Phase::Bus, Some(cost)) if to != game.position => msg("travel-roll-first").arg("cost", cost),
        (phase, cost) => travel_status(phase, to == game.position, cost.is_some()),
    };
    (msg("ui-travel-here"), detail)
}

fn choice_offset(index: usize, count: usize) -> Vec2 {
    let angle =
        -std::f32::consts::FRAC_PI_2 + index as f32 * std::f32::consts::TAU / count.max(1) as f32;
    Vec2::new(angle.cos() * 144., angle.sin() * 144.)
}
fn position(
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
    window: Single<&Window>,
    mut menus: Query<(&PlaceMenu, &mut Node, &mut Visibility, &mut UiTransform)>,
) {
    for (menu, mut node, mut visibility, mut transform) in &mut menus {
        let Ok(point) = camera.0.world_to_viewport(camera.1, menu.point) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        // Keep choices inside the map on small windows and near the viewport edges.
        let left = 8.;
        let width = (window.width() - RIGHT - left).max(1.);
        let height = (window.height() - TOP - CARD_PEEK).max(1.);
        let scale = (width / 432.).min(height / 400.).min(1.);
        let center = Vec2::new(
            point.x.clamp(
                left + 216. * scale,
                (left + width - 216. * scale).max(left + 216. * scale),
            ),
            point.y.clamp(
                TOP + 200. * scale,
                (TOP + height - 200. * scale).max(TOP + 200. * scale),
            ),
        );
        node.left = Val::Px(center.x - 216.);
        node.top = Val::Px(center.y - 200.);
        // Scale around the center; the menu still tracks the selected building while panning.
        transform.scale = Vec2::splat(scale);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_travel_button_says_its_price_or_why_it_is_out_of_reach() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data, 1867);
        let distances = game.travel_distances();
        let (far, cost) = distances.iter().max_by_key(|(_, cost)| **cost).unwrap();
        let says = |game: &Game| travel_words(game, far).1.english();
        game.phase = Phase::Bus;
        assert!(says(&game).contains("Roll"), "{}", says(&game));
        game.phase = Phase::Move { steps: cost - 1 };
        assert!(says(&game).contains("Too far"), "{}", says(&game));
        game.phase = Phase::Move { steps: *cost };
        assert!(says(&game).contains(&format!("{cost} of {cost}")), "{}", says(&game));
    }

    #[test]
    fn call_home_shows_the_limit_and_the_configured_gain() {
        let mut data = GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        data.config.depression_recover = 4;
        let mut game = Game::new(Arc::new(data), 1867);
        game.phase = Phase::Node;
        game.student.social = 0;
        game.student.depressed = true;
        let options = game.node_options();
        let index = recommended_option(&game).unwrap();
        assert_eq!(options[index].kind, ht_core::game::NodeOptionKind::CallHome);
        assert!(node_option_text(&game, &options[index]).english().contains("+4 Social"));
        assert!(option_preview(&game, index).english().contains("One call per campaign"));
        assert!(game.burnout_warning().unwrap().english().contains("Reach 4 Social"));
    }

    #[test]
    fn class_preview_shows_the_scheduled_opponent_and_total_credits() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data, 1867);
        game.position = game.map().nodes.iter().find(|n| n.kind == "university").unwrap().id.clone();
        game.phase = Phase::Node;
        for (round, enemy, credits) in [
            (1, "bad_professor", 8),
            (2, "sabotaging_colleague", 6),
            (3, "exam_proctor", 10),
        ] {
            game.round = round;
            let preview = option_preview(&game, 0).english();
            assert!(preview.contains(&game.data.enemies[enemy].name), "{preview}");
            assert!(preview.contains(&format!("{credits} ECTS")), "{preview}");
            assert_eq!(preview.matches("ECTS").count(), 1);
        }
    }

    #[test]
    fn housing_preview_discloses_encounter_and_conditional_rewards() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data, 1867);
        game.position = game
            .map()
            .nodes
            .iter()
            .find(|node| node.kind == "residence")
            .unwrap()
            .id
            .clone();
        game.phase = Phase::Node;
        let preview = option_preview(&game, 0).english();
        assert!(preview.contains("Encounter"));
        assert!(preview.contains("On victory"));
        game.student.money = 0;
        assert_eq!(
            recommended_option(&game),
            None,
            "cannot recommend an unaffordable victory cost"
        );
    }

    #[test]
    fn housing_details_keep_override_rents_and_next_due_round_explicit() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data, 1867);
        game.position = game
            .map()
            .nodes
            .iter()
            .find(|node| node.kind == "cheap_residence")
            .unwrap()
            .id
            .clone();
        game.phase = Phase::Node;
        assert!(option_details(&game, 0).english().contains("€300"));
        assert!(option_details(&game, 0).english().contains("after victory"));
        let interval = game.data.config.rent_interval;
        game.round = interval;
        assert!(
            housing_details(&game)
                .english()
                .contains(&format!("in {interval} rounds"))
        );
        game.round = interval - 1;
        assert!(housing_details(&game).english().contains("in 1 round."));
    }

    #[test]
    fn choices_are_spaced_evenly_around_the_place() {
        for count in 1..=6 {
            for i in 0..count {
                assert!((choice_offset(i, count).length() - 144.).abs() < 0.001);
                for j in i + 1..count {
                    assert!(choice_offset(i, count).distance(choice_offset(j, count)) > 140.);
                }
            }
        }
    }
}

#[derive(Component)]
struct HeaderHintRoot;
fn header_hints(
    mut commands: Commands,
    hints: Query<(&bevy::picking::hover::Hovered, &HeaderHint)>,
    actions: Query<(&bevy::picking::hover::Hovered, &ActionHint)>,
    roots: Query<Entity, With<HeaderHintRoot>>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
) {
    for root in &roots {
        commands.entity(root).despawn();
    }
    let Some(fonts) = fonts else {
        return;
    };
    let action = actions
        .iter()
        .find(|(hover, _)| hover.get())
        .map(|(_, hint)| hint.0.clone());
    let hint = action.clone().or_else(|| {
        hints
            .iter()
            .find(|(hover, _)| hover.get())
            .map(|(_, hint)| hint.0.clone())
    });
    let Some(hint) = hint else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    commands
        .spawn((
            HeaderHintRoot,
            Pickable::IGNORE,
            GlobalZIndex(1000),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(cursor.x.min((window.width() - 248.).max(0.))),
                top: Val::Px(if action.is_some() {
                    (cursor.y + 18.).min((window.height() - 240.).max(TOP))
                } else {
                    TOP + 4.
                }),
                width: Val::Px(240_f32.min((window.width() - 16.).max(1.))),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(9.)),
                border: UiRect::all(Val::Px(3.)),
                border_radius: BorderRadius::all(Val::Px(8.)),
                ..default()
            },
            framed(),
        ))
        .with_child((text(&fonts, hint, 12., INK),
            Node { width: Val::Percent(100.), min_width: Val::Px(0.), ..default() },
            TextLayout::linebreak(bevy::text::LineBreak::WordBoundary)));
}

fn recommended_option(game: &Game) -> Option<usize> {
    use ht_core::game::NodeOptionKind;
    let node = game.map().node(&game.position)?;
    let kind = game.data.node_types.get(&node.kind)?;
    game.node_options().iter().enumerate().filter_map(|(index, option)| {
        if !option.available { return None; }
        if option.kind == NodeOptionKind::CallHome {
            return Some((index, 120));
        }
        let NodeOptionKind::Action(action) = option.kind else { return None; };
        let action = &kind.actions[action];
        if action.on_win.iter().any(|effect| matches!(effect, Effect::Money { amount } if *amount < -game.student.money)) { return None; }
        let score = action.effects.iter().chain(&action.on_win)
            .map(|effect| crate::guidance::value(game, effect)).max().unwrap_or(0);
        (score > 0).then_some((index, score))
    }).max_by_key(|(_, score)| *score).map(|(index, _)| index)
}
fn option_preview(game: &Game, index: usize) -> UiText {
    use ht_core::game::NodeOptionKind;
    let Some(option) = game.node_options().get(index).cloned() else {
        return UiText::default();
    };
    match option.kind {
        NodeOptionKind::Action(index) => {
            let node = game.map().node(&game.position).unwrap();
            let action = &game.data.node_types[&node.kind].actions[index];
            let mut parts = Vec::new();
            if !action.effects.is_empty() {
                parts.push(effects_text(&action.effects));
            }
            if let Some(enemy) = &action.encounter {
                parts.push(msg("ux-action-encounter").arg(
                    "enemy",
                    content("enemy", enemy, "name", &game.data.enemies[enemy].name),
                ));
                // A class can award extra credits on top of the opponent's
                // usual payout. Show the total the student is playing for.
                let mut rewards = game.data.enemies[enemy].win.clone();
                for bonus in &action.on_win {
                    if let Effect::Ects { amount } = bonus
                        && let Some(Effect::Ects { amount: total }) =
                            rewards.iter_mut().find(|e| matches!(e, Effect::Ects { .. }))
                    {
                        *total += amount;
                    } else {
                        rewards.push(bonus.clone());
                    }
                }
                if !rewards.is_empty() {
                    parts.push(msg("ux-action-on-win").arg("effects", effects_text(&rewards)));
                }
            }
            if !option.available {
                parts.push(msg("ux-action-unaffordable"));
            }
            if parts.is_empty() {
                UiText::default()
            } else {
                text_list(parts)
            }
        }
        NodeOptionKind::Store => {
            msg("ux-action-store").arg("deals", game.deals_left())
        }
        NodeOptionKind::Leave => msg("ux-action-end-turn"),
        NodeOptionKind::CallHome => msg("ux-action-call-home"),
        NodeOptionKind::Garment(index) => {
            let garment = &game.data.garments.as_ref().expect("offered").garments[index];
            let mut parts = vec![game.garment_effect(garment), msg("ux-action-garment")];
            if !option.available {
                parts.push(msg("ux-action-unaffordable"));
            }
            ht_core::message::sentences(parts)
        }
        NodeOptionKind::Hospital => {
            if game.student.injury == 0 {
                msg("ux-action-hospital-fine")
            } else if option.available {
                msg("ux-action-hospital")
            } else {
                msg("ux-action-unaffordable")
            }
        }
        NodeOptionKind::Rest => {
            let mut parts = vec![effects_text(&[
                Effect::Draw {
                    amount: game.data.config.rest_draw,
                },
                Effect::Social {
                    amount: game.data.config.rest_social,
                },
            ])];
            let sleep = game.data.injuries.as_ref().map_or(0, |i| i.sleep);
            let healed = sleep.min(game.student.injury);
            if healed > 0 {
                parts.push(msg("ux-action-rest-heals").arg("n", healed));
            }
            text_list(parts)
        }
        NodeOptionKind::Exit => {
            if game.waiting_boss().is_some() {
                msg("ux-exit-boss-action")
            } else if game.objective_met() {
                msg("ux-exit-ready-action")
            } else {
                msg("ux-action-exit-locked")
            }
        }
    }
}

/// Base rent is explicit: future seasonal multipliers can change the amount paid.
pub(crate) fn housing_details(game: &Game) -> UiText {
    let interval = game.data.config.rent_interval.max(1);
    let home = msg("ux-housing-details")
        .arg(
            "housing",
            content("housing", &game.housing().id, "name", &game.housing().name),
        )
        .arg("rent", game.student.rent)
        .arg("interval", interval)
        .arg("rounds", interval - game.round % interval);
    if game.student.debt == 0 {
        return home;
    }
    msg("ux-debt-details").arg("home", home).arg("debt", game.student.debt)
}
fn option_details(game: &Game, index: usize) -> UiText {
    use ht_core::game::NodeOptionKind;
    let mut parts = vec![option_preview(game, index)];
    if let Some(option) = game.node_options().get(index)
        && let NodeOptionKind::Action(action) = option.kind
        && let Some(node) = game.map().node(&game.position)
    {
        let action = &game.data.node_types[&node.kind].actions[action];
        let effects = if action.encounter.is_some() {
            &action.on_win
        } else {
            &action.effects
        };
        for effect in effects {
            if let Effect::SetHousing { tier, rent } = effect {
                let Some(housing) = game
                    .data
                    .housing_index(tier)
                    .map(|index| &game.data.config.housing[index])
                else {
                    continue;
                };
                let label = if action.encounter.is_some() {
                    "ux-housing-after-victory"
                } else {
                    "ux-housing-after-action"
                };
                parts.push(
                    msg(label)
                        .arg("rent", rent.unwrap_or(housing.rent))
                        .arg("interval", game.data.config.rent_interval),
                );
            }
        }
    }
    text_list(parts)
}
