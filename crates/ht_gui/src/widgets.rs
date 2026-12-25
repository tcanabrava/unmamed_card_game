//! Small UI building blocks: text, buttons, effect descriptions.

use crate::prelude::*;

pub(crate) fn text(fonts: &Fonts, s: impl Into<UiText>, size: f32, color: Color) -> impl Bundle {
    let source = s.into();
    (
        Text::new(source.english()),
        TranslatedText(source),
        TextFont::from_font_size(size).with_font(fonts.regular.clone()),
        TextColor(color),
        Pickable::IGNORE,
    )
}

pub(crate) fn bold(fonts: &Fonts, s: impl Into<UiText>, size: f32, color: Color) -> impl Bundle {
    let source = s.into();
    (
        Text::new(source.english()),
        TranslatedText(source),
        TextFont::from_font_size(size).with_font(fonts.bold.clone()),
        TextColor(color),
        Pickable::IGNORE,
    )
}

pub(crate) fn button(
    p: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: impl Into<UiText>,
    action: Option<UiAction>,
) {
    let enabled = action.is_some();
    let mut e = p.spawn((
        Node {
            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(if enabled {
            BUTTON
        } else {
            Color::srgb(0.13, 0.13, 0.15)
        }),
    ));
    e.with_child(text(fonts, label, 15.0, if enabled { TEXT } else { DIM }));
    if let Some(a) = action {
        e.insert((
            a,
            Hoverable {
                base: BUTTON,
                hover: BUTTON_HOVER,
            },
        ));
    }
}

/// Navy card with a gold edge: every pop-up over the map. Give the node a
/// 2 px border to show the edge.
pub(crate) fn framed() -> impl Bundle {
    (
        BackgroundColor(NAVY),
        BorderColor::all(FRAME),
        BoxShadow::new(Color::srgba(0., 0., 0., 0.55), px(0.), px(6.), px(0.), px(14.)),
    )
}

/// The one gold button that moves the game on.
pub(crate) fn primary_button(
    p: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: impl Into<UiText>,
    action: UiAction,
) {
    p.spawn((
        Node {
            padding: UiRect::axes(Val::Px(20.), Val::Px(11.)),
            border: UiRect::all(Val::Px(2.)),
            border_radius: BorderRadius::all(Val::Px(8.)),
            ..default()
        },
        BackgroundColor(GOLD),
        BorderColor::all(INK),
        BoxShadow::new(Color::srgba(0., 0., 0., 0.55), px(0.), px(4.), px(0.), px(0.)),
        action,
        Hoverable { base: GOLD, hover: Color::srgb(1., 0.92, 0.55) },
    ))
    .with_child(bold(fonts, label, 17., INK));
}

pub(crate) fn effects_text(effects: &[Effect]) -> UiText {
    text_list(effects.iter().map(|effect| match effect {
        Effect::Money { amount } => msg("effect-money").arg("amount", signed(*amount)),
        Effect::Grades { amount } => msg("effect-grades").arg("amount", signed(*amount)),
        Effect::Social { amount } => msg("effect-social").arg("amount", signed(*amount)),
        Effect::Ects { amount } => msg("effect-ects").arg("amount", signed(*amount)),
        Effect::Resolve { amount } => msg("effect-resolve").arg("amount", signed(*amount)),
        Effect::Peek { amount } => msg("effect-peek").arg("count", *amount),
        Effect::Draw { amount } => msg("effect-draw").arg("count", *amount),
        Effect::Bus { amount } => msg("effect-bus").arg("amount", signed(*amount)),
        Effect::Rent { amount } => msg("effect-rent").arg("amount", signed(*amount)),
        Effect::SetHousing { tier, .. } => msg("effect-housing").arg("tier", tier.as_str()),
        Effect::SpawnEnemy { .. } => msg("effect-enemy"),
        Effect::MoveTo { .. } => msg("effect-move"),
        Effect::Raid => msg("effect-raid"),
    }))
}

pub(crate) fn pips(filled: i32, total: i32, on: char, off: char) -> String {
    (0..total.max(filled))
        .map(|i| if i < filled { on } else { off })
        .collect()
}
