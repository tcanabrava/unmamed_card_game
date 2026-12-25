//! Colours: season palettes, node and edge colours, UI colours.

use crate::prelude::*;

pub(crate) struct Palette {
    pub(crate) background: Color,
    pub(crate) accent: Color,
}

pub(crate) fn palette(season: &str) -> Palette {
    match season {
        "summer" => Palette { background: Color::srgb(0.16, 0.25, 0.19), accent: Color::srgb(0.98, 0.80, 0.30) },
        "autumn" => Palette { background: Color::srgb(0.24, 0.15, 0.10), accent: Color::srgb(0.95, 0.55, 0.20) },
        "winter" => Palette { background: Color::srgb(0.11, 0.15, 0.23), accent: Color::srgb(0.70, 0.85, 1.00) },
        "spring" => Palette { background: Color::srgb(0.15, 0.22, 0.17), accent: Color::srgb(0.98, 0.62, 0.78) },
        _ => Palette { background: Color::srgb(0.12, 0.12, 0.12), accent: Color::WHITE },
    }
}

pub(crate) fn node_color(kind: &str) -> Color {
    match kind {
        "street" => Color::srgb(0.85, 0.85, 0.82),
        "hub" => Color::srgb(0.55, 0.60, 0.75),
        "friend" => Color::srgb(0.40, 0.75, 0.45),
        "bridge" => Color::srgb(0.85, 0.20, 0.20),
        "bar" => Color::srgb(0.65, 0.40, 0.80),
        "restaurant" => Color::srgb(0.90, 0.55, 0.25),
        "job" => Color::srgb(0.45, 0.55, 0.65),
        "university" => Color::srgb(0.30, 0.55, 0.95),
        "residence" => Color::srgb(0.25, 0.70, 0.70),
        "cheap_residence" => Color::srgb(0.20, 0.50, 0.50),
        "abandoned" => Color::srgb(0.50, 0.45, 0.40),
        _ => Color::srgb(0.6, 0.6, 0.6),
    }
}

pub(crate) const PANEL: Color = Color::srgb(0.06, 0.06, 0.08);

/// Table furniture: the card piles, the die and the status chips.
pub(crate) const NAVY: Color = Color::srgb(0.075, 0.12, 0.18);
pub(crate) const FRAME: Color = Color::srgb(0.65, 0.57, 0.35);

pub(crate) const BUTTON: Color = Color::srgb(0.20, 0.22, 0.28);

pub(crate) const BUTTON_HOVER: Color = Color::srgb(0.30, 0.34, 0.44);

pub(crate) const DIM: Color = Color::srgb(0.55, 0.55, 0.60);

pub(crate) const TEXT: Color = Color::srgb(0.93, 0.93, 0.93);

pub(crate) const GOOD: Color = Color::srgb(0.45, 0.85, 0.45);

pub(crate) const BAD: Color = Color::srgb(0.95, 0.40, 0.35);

pub(crate) const GOLD: Color = Color::srgb(1.0, 0.82, 0.2);

pub(crate) const INK: Color = Color::srgb(0.12, 0.12, 0.14);

/// Paper: everything the player reads or chooses looks like a playing card.
pub(crate) const PAPER_BUTTON: Color = Color::srgb(0.90, 0.85, 0.73);
pub(crate) const PAPER_HOVER: Color = Color::srgb(1.0, 0.88, 0.50);
/// Secondary ink on paper.
pub(crate) const PENCIL: Color = Color::srgb(0.36, 0.34, 0.40);
/// The coloured tab of a card, and accents on paper.
pub(crate) const TAB: Color = Color::srgb(0.05, 0.37, 0.39);
pub(crate) const GOOD_INK: Color = Color::srgb(0.08, 0.42, 0.20);
/// Gold that stays readable on paper.
pub(crate) const GOLD_INK: Color = Color::srgb(0.53, 0.33, 0.02);
pub(crate) const BAD_INK: Color = Color::srgb(0.74, 0.12, 0.16);

pub(crate) const CARD_FACE: Color = Color::srgb(0.97, 0.95, 0.89);
