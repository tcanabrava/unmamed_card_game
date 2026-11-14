//! A 3D city map for Bevy.
//!
//! Knows nothing about any particular game: the host describes what is on
//! the map (which places, which pieces, what the labels say) and this crate
//! draws it.
//!
//! - [`layout`]: what each kind of map item is allowed to show at a zoom
//!   level (`MapRole`) and collision-free screen placement of labels.
//! - [`markers`]: 3D board pieces (`MarkerPiece`, `MarkerAssets`) with
//!   [`marker_icons`] sign faces and the [`marker_mesh`] house roof.
//! - [`camera`]: the tilting city camera (`CameraControl`), driven by what
//!   the host asks it to look at, and screen-constant marker sizing.
//! - [`city`]: a baked `ht_terrain` city uploaded as ground, water and
//!   building meshes (`CityView`).
//! - [`exploration`]: what the player has seen (`Exploration`), the fog
//!   plane over the rest, and its save format.
//! - [`building_fade`]: vertex-coloured city meshes whose buildings fade
//!   smoothly out of the way of a route.
//! - [`scene`]: the places the host describes (`MapScene`), kept as
//!   retained entities, and their labels laid out on screen.
//! - [`travel`]: a piece hopping along a street path (`TravelMotion`).
//! - [`weather`]: falling particles in a host-chosen style.
//! - [`water`]: the animated water material.

pub mod bounds;
pub mod building_fade;
pub mod camera;
pub mod city;
pub mod exploration;
pub mod layout;
pub mod marker_icons;
pub mod marker_mesh;
pub mod markers;
pub mod scene;
pub mod travel;
pub mod water;
pub mod weather;

pub use bounds::*;
pub use building_fade::*;
pub use camera::*;
pub use city::*;
pub use exploration::*;
pub use layout::*;
pub use markers::*;
pub use scene::*;
pub use travel::*;
pub use weather::*;

/// Navigation overlays sit above the tallest generated tower.
pub const MAP_HEIGHT: f32 = 130.0;

/// Closest zoom (1 = one map unit per screen pixel; bigger = further away).
pub const MIN_ZOOM: f32 = 0.35;

/// Furthest zoom.
pub const MAX_ZOOM: f32 = 3.5;

/// Street names are only shown when zoomed in closer than this.
pub const STREET_LABEL_ZOOM: f32 = 0.85;
