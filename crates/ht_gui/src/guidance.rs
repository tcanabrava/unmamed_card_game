//! Explain useful choices without moving the player or revealing unknown places.
use crate::prelude::*;
use ht_core::data::{Effect, Objective};

pub(crate) struct NextChoice {
    pub id: String,
    pub name: UiText,
    pub reason: UiText,
    pub cost: u32,
    pub threat: bool,
    score: i32,
    metres: u32,
}

fn value(game: &Game, effect: &Effect) -> i32 {
    let mut score = 0;
    for objective in &game.map().objective {
        score = score.max(match (objective, effect) {
            (Objective::Housing { at_least }, Effect::SetHousing { tier, .. }) => {
                let want = game.data.housing_index(at_least).unwrap();
                let next = game.data.housing_index(tier).unwrap();
                if game.student.housing < want && next >= want {
                    100
                } else {
                    0
                }
            }
            (Objective::Ects { at_least }, Effect::Ects { amount })
                if game.student.ects < *at_least && *amount > 0 =>
            {
                90
            }
            (Objective::Grades { at_least }, Effect::Grades { amount })
                if game.student.grades < *at_least && *amount > 0 =>
            {
                90
            }
            (Objective::Money { at_least }, Effect::Money { amount })
                if game.student.money < *at_least && *amount > 0 =>
            {
                90
            }
            _ => 0,
        });
    }
    score.max(match effect {
        Effect::Money { amount } if *amount > 0 => {
            if game.student.money < 150 {
                110
            } else {
                20
            }
        }
        Effect::Grades { amount } if *amount > 0 => {
            if game.student.grades <= 10 {
                110
            } else {
                30
            }
        }
        Effect::Social { amount } if *amount > 0 => {
            if game.student.social <= 3 {
                110
            } else {
                0
            }
        }
        Effect::Ects { amount } if *amount > 0 => 30,
        _ => 0,
    })
}

pub(crate) fn next_choices(
    game: &Game,
    exploration: &Exploration,
    terrain: &TerrainCache,
) -> Vec<NextChoice> {
    let Phase::Move { steps } = game.phase else {
        return Vec::new();
    };
    let costs = game.travel_distances();
    let mut choices = Vec::new();
    for node in &game.map().nodes {
        let Some(&cost) = costs.get(&node.id).filter(|cost| **cost <= steps) else {
            continue;
        };
        let point = map_point(node, terrain);
        let known = exploration.known(point);
        let threat = exploration.visible(point)
            && (game.police == node.id || game.node_enemies.contains_key(&node.id));
        let metres = game
            .map()
            .distance_metres(&game.position, &node.id)
            .unwrap_or(cost);
        if game.objective_met() && node.id == game.map().exit {
            choices.push(NextChoice {
                id: node.id.clone(),
                name: if known {
                    place_name(game, &node.id)
                } else {
                    msg("ui-chapter-goal-unexplored")
                },
                reason: msg("ui-chapter-requirements-met-reach-this-destination-to-leave"),
                cost,
                threat,
                score: 200,
                metres,
            });
            continue;
        }
        if !known {
            continue;
        }
        if exploration.visible(point)
            && game
                .laws
                .get(&node.id)
                .is_some_and(|law| game.data.laws[&law.law].blocks)
        {
            continue;
        }
        let mut best = None;
        for (action_index, action) in game.data.node_types[&node.kind].actions.iter().enumerate() {
            let success = action.encounter.is_some();
            let effects = if success {
                &action.on_win
            } else {
                &action.effects
            };
            let score = effects
                .iter()
                .map(|effect| value(game, effect))
                .max()
                .unwrap_or(0);
            let price = game.scaled_cost(action.cost).max(0);
            let outcome_cost: i32 = effects
                .iter()
                .filter_map(|e| match e {
                    Effect::Money { amount } if *amount < 0 => Some(-amount),
                    _ => None,
                })
                .sum();
            if score == 0 || price + outcome_cost > game.student.money {
                continue;
            }
            let empty = || UiText::Raw(String::new());
            let reason = msg("suggestion-reason")
                .arg(
                    "goal",
                    if score == 100 || score == 90 {
                        msg("suggestion-goal")
                    } else {
                        empty()
                    },
                )
                .arg(
                    "action",
                    content(
                        "action",
                        &format!("{}-{action_index}", node.kind),
                        "label",
                        &action.label,
                    ),
                )
                .arg(
                    "encounter",
                    if success {
                        msg("suggestion-encounter")
                    } else {
                        empty()
                    },
                )
                .arg(
                    "cost",
                    if price > 0 {
                        msg("suggestion-cost").arg("cost", price)
                    } else {
                        empty()
                    },
                )
                .arg(
                    "success-cost",
                    if outcome_cost > 0 {
                        msg("suggestion-success-cost").arg("cost", outcome_cost)
                    } else {
                        empty()
                    },
                );
            if best.as_ref().is_none_or(|(old, _)| score > *old) {
                best = Some((score, reason));
            }
        }
        if let Some((score, reason)) = best {
            choices.push(NextChoice {
                id: node.id.clone(),
                name: place_name(game, &node.id),
                reason,
                cost,
                threat,
                score,
                metres,
            });
        }
    }
    choices.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(a.threat.cmp(&b.threat))
            .then(a.cost.cmp(&b.cost))
            .then(a.metres.cmp(&b.metres))
            .then(a.id.cmp(&b.id))
    });
    if choices.first().is_some_and(|choice| choice.score >= 85) {
        choices.retain(|choice| choice.score >= 85);
    }
    choices.truncate(
        if choices.first().is_some_and(|choice| choice.score == 200) {
            1
        } else {
            2
        },
    );
    if choices.is_empty()
        && let Some(node) = game
            .map()
            .nodes
            .iter()
            .filter(|n| {
                n.id != game.position
                    && costs.get(&n.id).is_some_and(|cost| *cost <= steps)
                    && !exploration.known(map_point(n, terrain))
            })
            .min_by_key(|n| {
                (
                    costs[&n.id],
                    game.map()
                        .distance_metres(&game.position, &n.id)
                        .unwrap_or(0),
                    &n.id,
                )
            })
        {
            choices.push(NextChoice {
                id: node.id.clone(),
                name: msg("ui-unexplored-building"),
                reason: msg("ui-explore-to-discover-its-purpose"),
                cost: costs[&node.id],
                threat: false,
                score: 0,
                metres: 0,
            });
        }
    choices
}

pub(crate) fn movement_guidance(
    panel: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
) {
    let choices = next_choices(&state.game, exploration, terrain);
    panel.spawn(bold(fonts, msg("ui-what-next"), 14., TEXT));
    if choices.is_empty() {
        panel.spawn(text(fonts,msg("ui-no-useful-destination-within-this-roll-you-can-stay-here-and-use-this-building-s-actions"),12.,DIM));
    }
    for choice in choices {
        let distance = if choice.cost == 0 {
            msg("ui-here")
        } else {
            msg("distance-points").arg("count", choice.cost)
        };
        button(
            panel,
            fonts,
            msg("suggestion-preview")
                .arg("place", choice.name)
                .arg("distance", distance),
            Some(UiAction::Locate(choice.id)),
        );
        panel.spawn(text(fonts, choice.reason, 12., DIM));
        if choice.threat {
            panel.spawn(text(
                fonts,
                msg("ui-visible-threat-at-this-destination"),
                12.,
                BAD,
            ));
        }
    }
    panel.spawn(text(fonts,msg("ui-suggestions-preview-a-place-travel-here-confirms-movement-threats-outside-sight-remain-unk"),11.,DIM));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (Game, Exploration, TerrainCache) {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::new(data, 1867);
        game.phase = Phase::Move { steps: 1 };
        let mut exploration = Exploration::default();
        exploration.reveal(
            game.seed,
            "city".into(),
            MapBounds {
                min: Vec2::splat(-8000.),
                max: Vec2::splat(8000.),
            },
            world(game.map().node(&game.position).unwrap().pos),
        );
        (game, exploration, TerrainCache::default())
    }
    fn remember_all(game: &Game, exploration: &mut Exploration) {
        let bounds = exploration.bounds().unwrap();
        for node in &game.map().nodes {
            exploration.reveal(game.seed, "city".into(), bounds, world(node.pos));
        }
        exploration.reveal(
            game.seed,
            "city".into(),
            bounds,
            world(game.map().node(&game.position).unwrap().pos),
        );
    }
    #[test]
    fn suggestions_fit_the_roll_and_do_not_mutate_the_game_or_fog() {
        let (game, exploration, terrain) = setup();
        let before = (game.position.clone(), game.round, exploration.revision);
        let choices = next_choices(&game, &exploration, &terrain);
        assert!(!choices.is_empty());
        assert_eq!(
            choices.len(),
            1,
            "a reachable goal should not be padded with low-priority suggestions"
        );
        assert!(choices.iter().all(|c| c.cost <= 1));
        assert!(choices[0].reason.starts_with("Chapter goal"));
        assert!(choices[0].reason.contains("requires winning an encounter"));
        assert_eq!(
            before,
            (game.position.clone(), game.round, exploration.revision)
        );
    }
    #[test]
    fn unknown_places_never_disclose_their_purpose_name_or_enemy() {
        let (mut game, _, terrain) = setup();
        game.phase = Phase::Move { steps: 100 };
        let exploration = Exploration::default();
        let ids: Vec<_> = game.map().nodes.iter().map(|n| n.id.clone()).collect();
        for id in ids {
            game.node_enemies.insert(id, "aggressive_drunk".into());
        }
        let choices = next_choices(&game, &exploration, &terrain);
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].name, "[?] Unexplored building");
        assert!(!choices[0].threat);
        assert_eq!(choices[0].reason, "Explore to discover its purpose");
        assert_ne!(choices[0].id, game.position);
    }
    #[test]
    fn hidden_threats_do_not_change_recommendations_or_warnings() {
        let (mut game, mut exploration, terrain) = setup();
        game.phase = Phase::Move { steps: 100 };
        remember_all(&game, &mut exploration);
        // Isolate a remembered destination outside current sight.
        let far = game
            .map()
            .nodes
            .iter()
            .find(|n| !exploration.visible(world(n.pos)) && n.kind == "job")
            .unwrap()
            .id
            .clone();
        let data = Arc::make_mut(&mut game.data);
        for kind in data.node_types.values_mut() {
            if kind.id != "job" {
                kind.actions.clear();
            }
        }
        let before = next_choices(&game, &exploration, &terrain);
        game.node_enemies.insert(far, "aggressive_drunk".into());
        let after = next_choices(&game, &exploration, &terrain);
        assert_eq!(
            before.iter().map(|c| (&c.id, c.threat)).collect::<Vec<_>>(),
            after.iter().map(|c| (&c.id, c.threat)).collect::<Vec<_>>()
        );
    }
    #[test]
    fn unaffordable_success_costs_are_not_recommended() {
        let (mut game, mut exploration, terrain) = setup();
        game.phase = Phase::Move { steps: 100 };
        remember_all(&game, &mut exploration);
        let data = Arc::make_mut(&mut game.data);
        for kind in data.node_types.values_mut() {
            if kind.id != "residence" {
                kind.actions.clear();
            }
        }
        game.student.money = 149;
        assert!(next_choices(&game, &exploration, &terrain).is_empty());
        game.student.money = 150;
        let choices = next_choices(&game, &exploration, &terrain);
        assert!(!choices.is_empty());
        assert!(choices[0].reason.contains("€150 on success"));
    }
    #[test]
    fn completed_chapter_can_guide_to_an_unexplored_goal_without_naming_it() {
        let (mut game, _, terrain) = setup();
        game.phase = Phase::Move { steps: 100 };
        game.student.housing = game.data.config.housing.len() - 1;
        let choices = next_choices(&game, &Exploration::default(), &terrain);
        assert_eq!(choices[0].id, game.map().exit);
        assert_eq!(choices[0].name, "Chapter goal · unexplored");
    }
    #[test]
    fn social_spending_is_suggested_only_for_an_urgent_social_need() {
        let (mut game, mut exploration, terrain) = setup();
        game.phase = Phase::Move { steps: 100 };
        remember_all(&game, &mut exploration);
        for kind in Arc::make_mut(&mut game.data).node_types.values_mut() {
            if kind.id != "bar" {
                kind.actions.clear();
            }
        }
        game.student.social = 5;
        assert!(next_choices(&game, &exploration, &terrain).is_empty());
        game.student.social = 3;
        assert!(!next_choices(&game, &exploration, &terrain).is_empty());
    }
}
