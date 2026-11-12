//! Small UI building blocks: text, buttons, effect descriptions.

use crate::prelude::*;

pub(crate) fn text(fonts: &Fonts, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont::from_font_size(size).with_font(fonts.regular.clone()),
        TextColor(color),
        Pickable::IGNORE,
    )
}

pub(crate) fn bold(fonts: &Fonts, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont::from_font_size(size).with_font(fonts.bold.clone()),
        TextColor(color),
        Pickable::IGNORE,
    )
}

pub(crate) fn button(p: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, action: Option<UiAction>) {
    let enabled = action.is_some();
    let mut e = p.spawn((
        Node {
            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(if enabled { BUTTON } else { Color::srgb(0.13, 0.13, 0.15) }),
    ));
    e.with_child(text(fonts, label, 15.0, if enabled { TEXT } else { DIM }));
    if let Some(a) = action {
        e.insert((a, Hoverable { base: BUTTON, hover: BUTTON_HOVER }));
    }
}

pub(crate) fn effects_text(effects: &[Effect]) -> String {
    let parts: Vec<String> = effects
        .iter()
        .map(|e| match e {
            Effect::Money { amount } => format!("{}€{}", if *amount < 0 { "−" } else { "+" }, amount.abs()),
            Effect::Grades { amount } => format!("{amount:+} grades"),
            Effect::Social { amount } => format!("{amount:+} social"),
            Effect::Ects { amount } => format!("{amount:+} ECTS"),
            Effect::Resolve { amount } => format!("{amount:+} resolve"),
            Effect::Peek { amount } => format!("peek at the next {amount} cards"),
            Effect::Draw { amount } => format!("draw {amount}"),
            Effect::Bus { amount } => format!("{amount:+} bus"),
            Effect::Rent { amount } => format!("rent {amount:+}"),
            Effect::SetHousing { tier, .. } => format!("housing: {tier}"),
            Effect::SpawnEnemy { .. } => "enemy appears".into(),
            Effect::MoveTo { .. } => "moves you".into(),
            Effect::Raid => "raid".into(),
        })
        .collect();
    if parts.is_empty() { "nothing".into() } else { parts.join(", ") }
}

pub(crate) fn pips(filled: i32, total: i32, on: char, off: char) -> String {
    (0..total.max(filled)).map(|i| if i < filled { on } else { off }).collect()
}
