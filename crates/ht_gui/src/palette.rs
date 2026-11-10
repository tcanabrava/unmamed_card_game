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

pub(crate) fn edge_color(kind: EdgeKind) -> Color {
    match kind {
        EdgeKind::Walk => Color::srgba(1.0, 1.0, 1.0, 0.22),
        EdgeKind::Bus => Color::srgba(0.98, 0.80, 0.30, 0.55),
        EdgeKind::Tram => Color::srgba(0.95, 0.30, 0.30, 0.85),
        EdgeKind::Train => Color::srgba(0.50, 0.70, 1.00, 0.85),
    }
}

pub(crate) const PANEL: Color = Color::srgb(0.06, 0.06, 0.08);

pub(crate) const BUTTON: Color = Color::srgb(0.20, 0.22, 0.28);

pub(crate) const BUTTON_HOVER: Color = Color::srgb(0.30, 0.34, 0.44);

pub(crate) const DIM: Color = Color::srgb(0.55, 0.55, 0.60);

pub(crate) const TEXT: Color = Color::srgb(0.93, 0.93, 0.93);

pub(crate) const GOOD: Color = Color::srgb(0.45, 0.85, 0.45);

pub(crate) const BAD: Color = Color::srgb(0.95, 0.40, 0.35);

pub(crate) const GOLD: Color = Color::srgb(1.0, 0.82, 0.2);

pub(crate) const INK: Color = Color::srgb(0.12, 0.12, 0.14);

pub(crate) const CARD_FACE: Color = Color::srgb(0.97, 0.95, 0.89);
