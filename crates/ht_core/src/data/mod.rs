//! Game content loaded from JSON (`assets/data/`).
//!
//! Everything a designer may want to extend lives in JSON. Ids are stable
//! `snake_case` strings that refer to each other; `GameData::load` checks all
//! of them and reports every problem with its file and id.
//!
//! Collections are `BTreeMap`s (not `HashMap`s) so iteration order — and
//! therefore every seeded run — is deterministic.

mod battle_season;
mod boss;
pub use battle_season::*;
pub use boss::*;
mod cards;
mod config;
mod effect;
mod garment;
mod injury;
mod load;
mod pair;
mod rarity;
mod stores;
mod street;
mod validate;
mod world;

pub use cards::*;
pub use config::*;
pub use effect::*;
pub use garment::{Garment, Garments, Impression};
pub use injury::*;
pub use load::*;
pub use pair::*;
pub use rarity::*;
pub use stores::*;
pub use street::*;
pub use world::*;

mod difficulty;
pub use difficulty::*;
