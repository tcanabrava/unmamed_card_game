//! Reveals the city around the student and hides narration about places out of sight.
use crate::prelude::*;

pub(crate) fn update_exploration(
    motion: Option<Res<TravelMotion>>,
    mut state: ResMut<UiState>,
    terrain: Res<TerrainCache>,
    mut exploration: ResMut<Exploration>,
) {
    if motion.as_ref().is_some_and(|m|m.busy() && !m.reveal_due) {return;}
    let Some(bounds) = terrain.bounds else {
        return;
    };
    let Some(node) = state.game.map().node(&state.game.position) else {
        return;
    };
    let key = state
        .game
        .map()
        .city
        .clone()
        .unwrap_or_else(|| state.game.map().id.clone());
    if !terrain.open_map && exploration.fraction() == 1. {
        exploration.reset_run();
    }
    if exploration.reveal(state.game.seed, key, bounds, motion.and_then(|m|m.position).map_or_else(||map_point(node,&terrain),|p|p.truncate())) {
        state.map_dirty = true;
        state.dirty = true;
    }
    if terrain.open_map && exploration.fraction() < 1. {
        exploration.chart_for_playtest();
        state.map_dirty = true;
        state.dirty = true;
    }
}

/// The core's public narration contains moving actor locations. Mask those
/// reports in the GUI when the named stop is outside sight, keeping the rules
/// and terminal narration unchanged.
pub(crate) fn fog_message(message:&UiText,map:&ht_core::data::Map,visible:impl Fn(&ht_core::data::MapNode)->bool)->UiText {
    let UiText::Message{id,args,..}=message else {
        let UiText::Raw(raw)=message else {unreachable!()};
        return fog_log_line(raw,map,visible);
    };
    let hidden=match id.as_str() {
        "core-turn-the-police-are-at"=>"fog-police-hidden",
        "core-turn-the-politician-passes-a-law-at"=>"fog-law-hidden",
        "core-effects-appears-at"=>"fog-threat-hidden",
        _=>return message.clone(),
    };
    let node=args.iter().find(|(key,_)|key=="node-id").and_then(|(_,arg)|match arg {Argument::Text(UiText::Raw(id))=>map.node(id),_=>None});
    if node.is_some_and(visible) {message.clone()}else{msg(hidden)}
}

pub(crate) fn fog_log_line(
    line: &str,
    map: &ht_core::data::Map,
    visible: impl Fn(&ht_core::data::MapNode) -> bool,
) -> UiText {
    let (prefix, separator, hidden) = if line.starts_with("The Police are at ") {
        (
            "The Police are at ",
            ".",
            "fog-police-hidden",
        )
    } else if line.starts_with("The Politician passes a law at ") {
        (
            "The Politician passes a law at ",
            ":",
            "fog-law-hidden",
        )
    } else if line.contains(" appears at ") {
        let prefix = line.split_once(" appears at ").unwrap().0.len() + " appears at ".len();
        (&line[..prefix], ".", "fog-threat-hidden")
    } else {
        return line.into();
    };
    let nodes: Vec<_> = map
        .nodes
        .iter()
        .filter(|n| line.starts_with(&format!("{prefix}{}{separator}", n.name)))
        .collect();
    if nodes.is_empty() || nodes.iter().any(|node| !visible(node)) {
        msg(hidden)
    } else {
        line.into()
    }
}
