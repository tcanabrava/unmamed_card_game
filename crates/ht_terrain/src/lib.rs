//! Procedural SimCity-style terrain under the city graph.
//!
//! The city graph (nodes, edges) is what the game is played on; this crate
//! draws a believable city around it: rivers in their valleys, roads along
//! the graph edges, street grids and buildings where nodes are dense, then
//! suburbs, fields and forests in the outskirts.
//!
//! - [`generate`] classifies every texel once into a [`Cell`]
//!   (water, road, roof, field...). It is deterministic for a given seed.
//! - [`Terrain::render`] turns cells into RGBA pixels for a [`Season`], so
//!   the same city can be green, orange, snowy or in blossom.
//!
//! No Bevy here: the GUI uploads the pixels as a texture, and the tests can
//! check the terrain headless.

mod cell;
mod generate;
mod geom;
mod lots;
mod noise;
mod render;

pub use cell::{Cell, Shade, Style};
pub use generate::{Terrain, generate};
pub use render::Season;
