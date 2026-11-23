//! Bevy layout and animation for playing cards. The host supplies fonts,
//! content, selection, and actions.
//!
//! Use [`card_face`] in a parent card's child spawner. Pass a suit, numeral,
//! color, and closures to spawn the corner text and the body. Use
//! [`FanLayout::position`] for the card's left and top coordinates in pixels
//! and its clockwise rotation in radians.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use ht_cards_view::card_face;
//!
//! fn spawn_card(mut commands: Commands) {
//!     commands
//!         .spawn(Node { width: Val::Px(180.0), height: Val::Px(240.0), ..default() })
//!         .with_children(|card| {
//!             card_face(
//!                 card,
//!                 "♥",
//!                 "7",
//!                 Color::srgb(0.7, 0.1, 0.2),
//!                 |corner, label, size, color| {
//!                     corner.spawn((Text::new(label), TextFont::from_font_size(size), TextColor(color)));
//!                 },
//!                 |body| {
//!                     body.spawn(Text::new("Prepare"));
//!                 },
//!             );
//!         });
//! }
//! ```
//!
//! For animated layouts, initialize [`animation::CardPoses`] and register
//! [`animation::animate_cards`] and [`animation::animate_departing_cards`]
//! in `Update`. Use [`animation::CardTween`] with [`animation::FanCard`],
//! a Bevy `Node`, and `UiTransform` for cards in the fan. Use
//! [`animation::CardExit`] to animate a card leaving the fan.
use bevy::prelude::*;
pub mod animation;

/// Spawn mirrored corner indices and an inset content column.
pub fn card_face(
    c: &mut ChildSpawnerCommands,
    suit: &str,
    index: &str,
    suit_color: Color,
    mut corner_text: impl FnMut(&mut ChildSpawnerCommands, &str, f32, Color),
    body: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let corner = |top: bool| Node {
        position_type: PositionType::Absolute,
        top: if top { Val::Px(8.0) } else { Val::Auto },
        left: if top { Val::Px(6.0) } else { Val::Auto },
        bottom: if top { Val::Auto } else { Val::Px(8.0) },
        right: if top { Val::Auto } else { Val::Px(6.0) },
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        width: Val::Px(34.0),
        ..default()
    };
    for top in [true, false] {
        let rot = UiTransform::from_rotation(Rot2::degrees(if top { 0.0 } else { 180.0 }));
        c.spawn((corner(top), rot, Pickable::IGNORE))
            .with_children(|k| {
                corner_text(k, index, 20.0, suit_color);
                corner_text(k, suit, 18.0, suit_color);
            });
    }
    c.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            min_height: Val::Px(0.),
            margin: UiRect {
                left: Val::Px(38.0),
                right: Val::Px(30.0),
                top: Val::Px(12.0),
                bottom: Val::Px(12.0),
            },
            row_gap: Val::Px(6.0),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(body);
}
/// Geometry of a hand fan, in viewport pixels.
pub struct FanLayout {
    pub viewport: Vec2,
    pub card_width: f32,
    pub radius: f32,
    pub peek: f32,
    pub side_padding: f32,
    pub max_spacing: f32,
}
impl FanLayout {
    /// Returns left, top and clockwise angle for one card.
    pub fn position(&self, index: usize, count: usize) -> (f32, f32, f32) {
        let spacing = if count > 1 {
            ((self.viewport.x - self.card_width - self.side_padding) / (count - 1) as f32)
                .min(self.max_spacing)
        } else {
            0.
        };
        let angle = (index as f32 - (count as f32 - 1.) / 2.) * spacing / self.radius;
        (
            self.viewport.x / 2. + self.radius * angle.sin() - self.card_width / 2.,
            self.viewport.y - self.peek + self.radius * (1. - angle.cos()),
            angle,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fan_is_centered_and_symmetric() {
        let layout = FanLayout {
            viewport: Vec2::new(1000., 700.),
            card_width: 200.,
            radius: 1000.,
            peek: 100.,
            side_padding: 260.,
            max_spacing: 120.,
        };
        assert_eq!(layout.position(0, 1), (400., 600., 0.));
        let (left, top, angle) = layout.position(0, 5);
        let (right, other_top, other_angle) = layout.position(4, 5);
        assert!((left + right + 200. - 1000.).abs() < 0.01);
        assert_eq!(top, other_top);
        assert_eq!(angle, -other_angle);
    }
}
