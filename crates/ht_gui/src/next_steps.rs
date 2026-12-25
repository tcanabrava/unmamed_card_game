//! Explicit progress and a short first-turn guide, using only known information.
use crate::prelude::*;
use ht_core::data::Objective;

pub(crate) fn objective_checklist(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
) {
    let game = &state.game;
    parent.spawn(bold(fonts, msg("ux-objective-checklist"), 15., TAB));
    for objective in &game.map().objective {
        let (met, label) = match objective {
            Objective::Ects { at_least } => (
                game.student.ects >= *at_least,
                msg("ux-progress")
                    .arg("label", msg("ux-stat-credits"))
                    .arg("current", game.student.ects)
                    .arg("target", *at_least),
            ),
            Objective::Grades { at_least } => (
                game.student.grades >= *at_least,
                msg("ux-progress")
                    .arg("label", msg("ux-stat-grades"))
                    .arg("current", game.student.grades)
                    .arg("target", *at_least),
            ),
            Objective::Money { at_least } => (
                game.student.money >= *at_least,
                msg("ux-progress")
                    .arg("label", msg("ux-stat-money"))
                    .arg("current", game.student.money)
                    .arg("target", *at_least),
            ),
            Objective::Housing { at_least } => {
                let wanted = game.data.housing_index(at_least).unwrap_or(usize::MAX);
                let name = game
                    .data
                    .config
                    .housing
                    .iter()
                    .find(|tier| tier.id == *at_least)
                    .map_or(at_least.as_str(), |tier| tier.name.as_str());
                (
                    game.student.housing >= wanted,
                    msg("ux-housing-progress")
                        .arg(
                            "current",
                            content("housing", &game.housing().id, "name", &game.housing().name),
                        )
                        .arg("target", content("housing", at_least, "name", name)),
                )
            }
        };
        parent.spawn(text(
            fonts,
            msg(if met {
                "ux-check-done"
            } else {
                "ux-check-pending"
            })
            .arg("requirement", label),
            12.,
            if met { GOOD_INK } else { INK },
        ));
    }
    let exit = game.map().node(&game.map().exit);
    let known = exit.is_some_and(|node| exploration.known(map_point(node, terrain)));
    let destination = if known {
        place_name(game, &game.map().exit)
    } else {
        msg("ui-chapter-goal-unexplored")
    };
    parent.spawn(text(
        fonts,
        msg(if game.objective_met() {
            "ux-exit-ready"
        } else {
            "ux-exit-locked"
        })
        .arg("place", destination),
        12.,
        if game.objective_met() { GOOD_INK } else { PENCIL },
    ));
    chip(
        parent,
        fonts,
        msg("ux-locate-goal"),
        Some(UiAction::Locate(game.map().exit.clone())),
        game.objective_met(),
    );
}

