//! `GameData`: loading every JSON file, then cross-checking them.

use super::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct GameData {
    pub config: Config,
    pub difficulty: String,
    pub difficulty_presets: BTreeMap<String, DifficultyPreset>,
    pub cards: BTreeMap<String, Card>,
    pub enemy_cards: BTreeMap<String, EnemyCard>,
    pub enemies: BTreeMap<String, Enemy>,
    pub system_cards: BTreeMap<String, SystemCard>,
    pub laws: BTreeMap<String, Law>,
    pub node_types: BTreeMap<String, NodeType>,
    /// In calendar order.
    pub seasons: Vec<Season>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub battle_seasons: Vec<BattleProfile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stores: Option<Stores>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rarities: Option<Rarities>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub injuries: Option<Injuries>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bosses: Option<Bosses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street: Option<Street>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pairs: Option<Pairs>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub garments: Option<Garments>,
    pub endings: Vec<Ending>,
    /// In play order (`config.maps`).
    pub maps: Vec<Map>,
}

trait HasId {
    fn id(&self) -> &str;
}

macro_rules! has_id {
    ($($t:ty),*) => { $(impl HasId for $t { fn id(&self) -> &str { &self.id } })* };
}
has_id!(Card, EnemyCard, Enemy, SystemCard, Law, NodeType, Ending);

fn read<T: DeserializeOwned>(dir: &Path, file: &str, errs: &mut Vec<String>) -> Option<T> {
    let path = dir.join(file);
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            errs.push(format!("{}: cannot read: {e}", path.display()));
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            errs.push(format!("{}: {e}", path.display()));
            None
        }
    }
}

fn index<T: HasId>(file: &str, items: Vec<T>, errs: &mut Vec<String>) -> BTreeMap<String, T> {
    let mut map = BTreeMap::new();
    for item in items {
        let id = item.id().to_string();
        if map.insert(id.clone(), item).is_some() {
            errs.push(format!("{file}: duplicate id '{id}'"));
        }
    }
    map
}

impl GameData {
    /// Loads and validates every file in `dir`. On failure returns *all*
    /// problems found, not just the first one.
    pub fn load(dir: impl AsRef<Path>) -> Result<Self, Vec<String>> {
        Self::load_difficulty(dir, "normal")
    }

    pub fn load_difficulty(dir: impl AsRef<Path>, difficulty: &str) -> Result<Self, Vec<String>> {
        if !["easy", "normal", "hard"].contains(&difficulty) {
            return Err(vec![format!("unknown difficulty {difficulty}")]);
        }
        let dir = dir.as_ref();
        let mut errs = Vec::new();

        let config: Option<Config> = read(dir, "config.json", &mut errs);
        let cards: Option<Vec<Card>> = read(dir, "cards.json", &mut errs);
        let enemy_cards: Option<Vec<EnemyCard>> = read(dir, "enemy_cards.json", &mut errs);
        let enemies: Option<Vec<Enemy>> = read(dir, "enemies.json", &mut errs);
        let system_cards: Option<Vec<SystemCard>> = read(dir, "system_cards.json", &mut errs);
        let laws: Option<Vec<Law>> = read(dir, "laws.json", &mut errs);
        let node_types: Option<Vec<NodeType>> = read(dir, "node_types.json", &mut errs);
        let seasons: Option<Vec<Season>> = read(dir, "seasons.json", &mut errs);
        let endings: Option<Vec<Ending>> = read(dir, "endings.json", &mut errs);

        let mut maps = Vec::new();
        // Chapters share a city: parse each (large) city file once.
        let mut cities: BTreeMap<String, Option<City>> = BTreeMap::new();
        if let Some(config) = &config {
            for id in &config.maps {
                let file = format!("maps/{id}.json");
                if let Some(mut map) = read::<Map>(dir, &file, &mut errs) {
                    if &map.id != id {
                        errs.push(format!("{file}: id is '{}', expected '{id}'", map.id));
                    }
                    let city = match &map.city {
                        Some(c) => {
                            let variant = format!("cities/{c}-{difficulty}.json");
                            let file = if difficulty != "normal" && dir.join(&variant).exists() {
                                variant
                            } else {
                                format!("cities/{c}.json")
                            };
                            if !cities.contains_key(&file) {
                                let city = read::<City>(dir, &file, &mut errs);
                                if let Some(city) = &city
                                    && &city.id != c
                                {
                                    errs.push(format!(
                                        "{file}: id is '{}', expected '{c}'",
                                        city.id
                                    ));
                                }
                                cities.insert(file.clone(), city);
                            }
                            cities[&file].clone()
                        }
                        None => None,
                    };
                    map.build(city);
                    maps.push(map);
                }
            }
        }

        // Any parse error makes cross-checking pointless.
        let (
            Some(mut config),
            Some(cards),
            Some(enemy_cards),
            Some(enemies),
            Some(system_cards),
            Some(laws),
            Some(node_types),
            Some(seasons),
            Some(endings),
        ) = (
            config,
            cards,
            enemy_cards,
            enemies,
            system_cards,
            laws,
            node_types,
            seasons,
            endings,
        )
        else {
            return Err(errs);
        };
        let difficulty_presets = match super::difficulty::load_presets(dir, &config) {
            Ok(presets) => presets,
            Err(errors) => {
                errs.extend(errors);
                BTreeMap::new()
            }
        };
        if !errs.is_empty() {
            return Err(errs);
        }
        difficulty_presets[difficulty].apply(&mut config);

        let data = GameData {
            difficulty: difficulty.into(),
            difficulty_presets,
            config,
            cards: index("cards.json", cards, &mut errs),
            enemy_cards: index("enemy_cards.json", enemy_cards, &mut errs),
            enemies: index("enemies.json", enemies, &mut errs),
            system_cards: index("system_cards.json", system_cards, &mut errs),
            laws: index("laws.json", laws, &mut errs),
            node_types: index("node_types.json", node_types, &mut errs),
            seasons,
            battle_seasons: read(dir, "battle_seasons.json", &mut errs).unwrap_or_default(),
            injuries: if dir.join("injuries.json").exists() {
                read(dir, "injuries.json", &mut errs)
            } else {
                None
            },
            bosses: if dir.join("bosses.json").exists() {
                read(dir, "bosses.json", &mut errs)
            } else {
                None
            },
            street: if dir.join("street.json").exists() {
                read(dir, "street.json", &mut errs)
            } else {
                None
            },
            garments: if dir.join("garments.json").exists() {
                read(dir, "garments.json", &mut errs)
            } else {
                None
            },
            pairs: if dir.join("pairs.json").exists() {
                read(dir, "pairs.json", &mut errs)
            } else {
                None
            },
            rarities: if dir.join("rarities.json").exists() {
                read(dir, "rarities.json", &mut errs)
            } else {
                None
            },
            stores: if dir.join("stores.json").exists() {
                read(dir, "stores.json", &mut errs)
            } else {
                None
            },
            endings,
            maps,
        };
        data.validate(&mut errs);
        if errs.is_empty() { Ok(data) } else { Err(errs) }
    }

    pub fn housing_index(&self, id: &str) -> Option<usize> {
        self.config.housing.iter().position(|h| h.id == id)
    }
}
