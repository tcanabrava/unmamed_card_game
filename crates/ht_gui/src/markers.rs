//! This game's signs and the retained map entities.
use crate::prelude::*;
use std::collections::BTreeMap;
pub(crate) fn place_symbol(kind: &str, known: bool) -> &'static str {
    if !known {
        return "?";
    }
    match kind {
        "residence" | "cheap_residence" | "friend" | "abandoned" => "⌂",
        "university" => "U",
        "job" => "€",
        "restaurant" => "F",
        "bar" => "B",
        "hub" => "T",
        _ => "•",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_signs_never_disclose_purpose() {
        for kind in [
            "residence",
            "job",
            "university",
            "hub",
            "bar",
            "restaurant",
            "street",
        ] {
            assert_eq!(place_symbol(kind, false), "?");
        }
        assert_ne!(place_symbol("hub", true), place_symbol("residence", true));
    }
}

#[derive(Resource, Default)]
pub(crate) struct MapEntityCache {
    pub key: Option<(usize, u64, usize)>,
    pub root: Option<Entity>,
    pub nodes: BTreeMap<String, (String, Entity)>,
}
