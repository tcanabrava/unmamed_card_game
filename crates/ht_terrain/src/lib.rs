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
//! - [`Terrain::building_footprints`] extracts simplified polygon outlines
//!   for the 3D city, preserving courtyards and concave buildings.
//!
//! No Bevy here: geometry and semantic tests run headless.

pub mod anchors;
pub mod baked;
mod cell;
mod footprint;
pub mod forest;
mod generate;
mod geom;
mod height;
mod lots;
mod noise;
pub mod real;
mod render;
pub mod roads;
pub mod street_routes;

pub use cell::{Cell, Shade, Style};
pub use footprint::{BuildingFootprint, roof_triangles};
pub use generate::{Terrain, generate};
pub use render::{Season, Surface, cell_color};

pub mod water;
