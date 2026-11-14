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

pub mod layout;
pub mod marker_icons;
pub mod marker_mesh;
pub mod markers;

pub use layout::*;
pub use markers::*;

/// Navigation overlays sit above the tallest generated tower.
pub const MAP_HEIGHT: f32 = 130.0;

/// Closest zoom (1 = one map unit per screen pixel; bigger = further away).
pub const MIN_ZOOM: f32 = 0.35;

/// Furthest zoom.
pub const MAX_ZOOM: f32 = 3.5;

/// Street names are only shown when zoomed in closer than this.
pub const STREET_LABEL_ZOOM: f32 = 0.85;
