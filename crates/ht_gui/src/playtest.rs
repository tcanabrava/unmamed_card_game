//! Reproducible GUI save fixtures for actual player sessions; no human results are inferred.
use crate::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) fn state_for(game: Game) -> UiState {
    let data = game.data.clone();
    let mut state = UiState {
        game,
        data,
        inspected: None,
        finder: PlaceFinder::default(),
        dirty: true,
        map_dirty: true,
        log: VecDeque::new(),
        selected: Vec::new(),
        picked: None,
        last_size: Vec2::ZERO,
        recenter: false,
        turn_marker: (0, 0),
        skip_opening: false,
    };
    state.pull_log();
    state
}
fn bounds_for(data: &GameData) -> Result<MapBounds, String> {
    let map = &data.maps[0];
    let bytes = city_bytes(ht_terrain::baked::map_fingerprint(map))
        .ok_or("Playtest map is not baked in this build.")?;
    let (centre, size) = ht_terrain::baked::load_city_bounds(bytes)?;
    let half = Vec2::from(size) * 0.5;
    let centre = world(centre);
    Ok(MapBounds {
        min: centre - half,
        max: centre + half,
    })
}

pub fn prepare_playtests(data_dir: &Path, directory: &Path) -> Result<Vec<PathBuf>, String> {
    let mut outputs = Vec::new();
    let mut manifest = Vec::new();
    std::fs::create_dir_all(directory.join("fixtures")).map_err(|e| e.to_string())?;
    for (name, difficulty, kind) in [
        ("01-discovery-normal", "normal", "discovery"),
        ("02-transit-normal", "normal", "transit"),
        ("03-resume-hard", "hard", "resume"),
        ("04-encounter-normal", "normal", "encounter"),
        ("05-entrances-normal", "normal", "entrances"),
        ("06-final-exam-normal", "normal", "exam"),
        ("07-discovery-easy", "easy", "discovery"),
        ("08-discovery-hard", "hard", "discovery"),
        ("09-arrival-avelune", "normal", "arrival"),
        ("10-peek-avelune", "normal", "peek"),
        ("11-call-home-dovaryn", "normal", "recovery"),
        ("12-map-cards-law", "normal", "map-cards"),
        ("13-chapter-reward-law", "normal", "reward"),
        ("14-bookshop-normal", "normal", "bookshop"),
        ("15-recycling-normal", "normal", "recycling"),
        ("16-clothes-normal", "normal", "clothes"),
        ("17-impression-good-normal", "normal", "impression-good"),
        ("18-impression-bad-normal", "normal", "impression-bad"),
    ] {
        let data =
            Arc::new(GameData::load_difficulty(data_dir, difficulty).map_err(|e| e.join("\n"))?);
        for id in ["gare", "place_paris", "auchan", "rue_strasbourg"] {
            if data.maps[0].node(id).is_none() {
                return Err("These playtests require the prepared Luxembourg maps.".into());
            }
        }
        let bounds = bounds_for(&data)?;
        let accelerated = matches!(kind, "exam" | "reward");
        let mut game = match kind {
            "map-cards" | "reward" => Game::new_with_deck(
                data.clone(),
                121,
                Some(ht_core::game::Nationality::Avelune),
                DeckStyle::Paperwork,
            )?,
            "arrival" | "peek" => {
                Game::new_campaign(data.clone(), 1867, ht_core::game::Nationality::Avelune)?
            }
            "recovery" => {
                Game::new_campaign(data.clone(), 1867, ht_core::game::Nationality::Dovaryn)?
            }
            _ => Game::new(data.clone(), 1867),
        };
        if kind == "map-cards" {
            game.story_page = 3;
            // A natural Law opening with two stackable movement bonuses.
            if ![
                "been_there_before",
                "rehearsed_commute",
                "annotated_folder",
                "mom_sent_money",
                "portuguese_cafe",
            ]
            .iter()
            .all(|id| game.hand.iter().any(|card| card == id))
            {
                return Err("The map card fixture lost its five playable cards.".into());
            }
        } else if kind == "recovery" {
            // Stop before the first call. Keep the actual hand, opponents and clock.
            // Which run gets there depends on how well the bot plays, so try a few.
            let mut found = false;
            for seed in 1867..1967 {
                let mut candidate =
                    Game::new_campaign(data.clone(), seed, ht_core::game::Nationality::Dovaryn)?;
                let mut rng = ht_core::rng::Rng::new(seed ^ 0x51);
                for _ in 0..50_000 {
                    while crate::story::story_active(&candidate) {
                        crate::story::advance_story(&mut candidate);
                    }
                    found = matches!(candidate.phase, Phase::Node) && candidate.student.depressed;
                    if found || !ht_core::bot::smart_step(&mut candidate, &mut rng) {
                        break;
                    }
                }
                if found {
                    game = candidate;
                    break;
                }
            }
            if !found {
                return Err("Recovery fixture did not reach the first call.".into());
            }
        } else if kind == "peek" {
            let mut found = false;
            for seed in 1867..1967 {
                let mut candidate =
                    Game::new_campaign(data.clone(), seed, ht_core::game::Nationality::Avelune)?;
                if let Some(index) = candidate
                    .hand
                    .iter()
                    .position(|id| id == "been_there_before")
                {
                    candidate.story_page = 3;
                    candidate.play_card(index)?;
                    game = candidate;
                    found = true;
                    break;
                }
            }
            if !found {
                return Err("No reproducible peek-card opening found.".into());
            }
        } else if kind != "arrival" {
            game.roll_bus()?;
        }
        if matches!(kind, "bookshop" | "recycling") {
            // Arrive at the first store of its kind; trading is up to the player.
            let stores = data.stores.as_ref().ok_or("Missing stores.json")?;
            let places = if kind == "bookshop" { &stores.bookshops } else { &stores.recycling };
            game.position = places.first().ok_or("No such store")?.clone();
            game.phase = Phase::Node;
        } else if kind == "clothes" {
            let rules = data.garments.as_ref().ok_or("Missing garments.json")?;
            game.position = rules.shops.first().ok_or("No clothes shop")?.clone();
            game.phase = Phase::Node;
        } else if let Some(wanted) = match kind {
            "impression-good" => Some(ht_core::data::Impression::Good),
            "impression-bad" => Some(ht_core::data::Impression::Bad),
            _ => None,
        } {
            // The first garment the landlord has this opinion of.
            let rules = data.garments.as_ref().ok_or("Missing garments.json")?;
            game.look.garment = rules
                .garments
                .iter()
                .find(|garment| garment.impression("landlord") == wanted)
                .ok_or("The landlord has no such opinion")?
                .id
                .clone();
            game.start_encounter(
                "landlord",
                ht_core::game::Context::Arrival,
                ht_core::game::Source::Street,
            );
        } else if kind == "transit" {
            // Use an actual high roll, rather than silently changing the movement rules.
            for seed in 1867..1967 {
                let mut candidate = Game::new(data.clone(), seed);
                candidate.roll_bus()?;
                if matches!(candidate.phase,Phase::Move{steps} if steps>=4) {
                    game = candidate;
                    break;
                }
            }
            game.set_travel_mode(ht_core::data::TravelMode::Transit)?;
        } else if kind == "resume" {
            game.travel("place_paris")?;
        } else if kind == "encounter" {
            game.travel("rue_strasbourg")?;
        } else if accelerated {
            // Explicitly accelerated diagnostic fixture; never used for difficulty win-rate results.
            for _ in 0..data.maps.len() {
                game.student.money = 10000;
                game.student.grades = 20;
                game.student.social = 10;
                game.student.ects = 60;
                game.student.housing = data.config.housing.len() - 1;
                game.student.rent = data.config.housing.last().unwrap().rent;
                game.position = game.map().exit.clone();
                game.phase = Phase::Node;
                let exit = game
                    .node_options()
                    .iter()
                    .position(|o| matches!(o.kind, ht_core::game::NodeOptionKind::Exit))
                    .ok_or("Missing chapter exit")?;
                game.choose_option(exit)?;
                if matches!(game.phase, Phase::Encounter(_)) {
                    game.clear_chapter();
                }
                if kind == "reward" {
                    game.story_page = 3;
                    let Phase::Draft { choices } = &game.phase else {
                        return Err("Reward fixture failed to reach the chapter draft.".into());
                    };
                    if !choices.iter().any(|id| game.deck_style.synergy(data.cards[id].battle)) {
                        return Err("Reward fixture needs a Law course match.".into());
                    }
                    break;
                }
                game.choose_draft(0)?;
            }
            if kind == "exam" && !matches!(game.phase, Phase::FinalExam(_)) {
                return Err("Endgame fixture failed to reach the final exam.".into());
            }
        }
        let mut state = state_for(game);
        let player = world(state.game.map().node(&state.game.position).unwrap().pos);
        let mut fog = Exploration::default();
        let key = state
            .game
            .map()
            .city
            .clone()
            .unwrap_or(state.game.map().id.clone());
        fog.reveal(
            state.game.seed,
            key.clone(),
            bounds,
            world(state.game.map().node("gare").unwrap().pos),
        );
        fog.reveal(state.game.seed, key, bounds, player);
        let fully_charted = matches!(kind, "transit" | "entrances" | "exam");
        if fully_charted {
            fog.chart_for_playtest();
        }
        let mut camera = CameraControl {
            focus: player + player_focus_offset(&state.game.phase) * 0.65,
            zoom: 0.65,
            ..default()
        };
        if kind == "transit" {
            state.inspected = Some("auchan".into());
            camera.zoom = 2.7;
            let target = world(state.game.map().node("auchan").unwrap().pos);
            camera.focus = (player + target) * 0.5 + Vec2::new(RIGHT / 2., -90.) * camera.zoom;
        } else if kind == "entrances" {
            state.inspected = Some("gare".into());
            camera.zoom = 0.55;
        } else if kind == "resume" {
            state.inspected = Some("place_paris".into());
            state.picked = Some(0);
            state.finder.filter = PlaceFilter::Housing;
        }
        state.notice(format!(
            "PLAYTEST FIXTURE · {name}{}",
            if accelerated {
                " · accelerated progression/stats"
            } else if fully_charted {
                " · map pre-charted for this task"
            } else {
                ""
            }
        ));
        let file = directory.join("fixtures").join(format!("{name}.json"));
        let session = SaveSession::new(file.clone(), data_dir.to_path_buf());
        session.save(&state, &fog, &camera)?;
        // Exercise the real GUI loader before reporting fixture readiness.
        let mut probe = state_for(Game::new(data, 7));
        let mut probe_fog = Exploration::default();
        let mut probe_camera = CameraControl::default();
        session.resume(&mut probe, &mut probe_fog, &mut probe_camera)?;
        if kind == "recovery"
            && !probe.game.node_options().iter().any(|option| {
                option.kind == ht_core::game::NodeOptionKind::CallHome && option.available
            })
        {
            return Err("Recovery fixture lost its call on resume.".into());
        }
        let revision = probe_fog.revision;
        let key = probe
            .game
            .map()
            .city
            .clone()
            .unwrap_or(probe.game.map().id.clone());
        probe_fog.reveal(
            probe.game.seed,
            key,
            bounds,
            world(probe.game.map().node(&probe.game.position).unwrap().pos),
        );
        if probe_fog.revision != revision || probe_fog.pixels() != fog.pixels() {
            return Err(format!(
                "{name}: fog would change on the first resumed frame"
            ));
        }
        manifest.push(serde_json::json!({"id":name,"difficulty":difficulty,"seed":state.game.seed,"nationality":state.game.nationality,"story_page":state.game.story_page,"fully_charted":fully_charted,"accelerated":accelerated,"automated_load_check":"passed","human_status":"pending","file":file}));
        outputs.push(file);
    }
    let record = serde_json::json!({"schema":1,"human_sessions_completed":0,"note":"Prepared scenarios only. No human usability or balance results have been collected.","scenarios":manifest});
    std::fs::write(
        directory.join("manifest.json"),
        serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(outputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scenarios_load_and_human_results_remain_pending() {
        let directory = std::env::temp_dir().join(format!("ht_playtests_{}", std::process::id()));
        let data = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let result = prepare_playtests(&data, &directory);
        let manifest = std::fs::read(directory.join("manifest.json"));
        let _ = std::fs::remove_dir_all(&directory);
        let files = result.unwrap();
        let template: serde_json::Value =
            serde_json::from_str(include_str!("../../../playtests/results-template.json")).unwrap();
        let tasks = template["tasks"].as_array().unwrap();
        assert_eq!(files.len(), tasks.len());
        let manifest: serde_json::Value = serde_json::from_slice(&manifest.unwrap()).unwrap();
        assert_eq!(manifest["human_sessions_completed"], 0);
        let scenarios = manifest["scenarios"].as_array().unwrap();
        assert_eq!(scenarios.len(), tasks.len());
        for scenario in scenarios {
            assert!(tasks.iter().any(|task| task["scenario"] == scenario["id"]));
            assert_eq!(scenario["human_status"], "pending");
            assert_eq!(scenario["automated_load_check"], "passed");
        }
    }
}
