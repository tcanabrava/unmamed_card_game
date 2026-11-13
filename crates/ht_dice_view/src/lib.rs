//! 3D dice for Bevy.
//!
//! Knows nothing about any particular game: a host asks for a die with a
//! number of sides and shows the result it already rolled (for example with
//! `ht_dice::Rng`). Presentation never consumes gameplay randomness.
//!
//! - [`mesh`]: bevelled d6 / d8 / d12 / d20 meshes with numbered faces.
//! - [`labels`]: the numeral atlas those faces are textured with.

pub mod labels;
pub mod mesh;
