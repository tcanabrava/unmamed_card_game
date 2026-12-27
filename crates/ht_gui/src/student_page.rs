//! "Who are you?": the first page of a new game. The student stands on the
//! left and changes with every choice on the right.
use crate::prelude::*;
use ht_core::game::Look;

const SWATCH: f32 = 38.;

pub(crate) fn student_choices(
    panel: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    assets: Option<&AssetServer>,
    wardrobe: &Wardrobe,
    look: &Look,
    effect: Option<UiText>,
) {
    panel.spawn(bold(fonts, msg("look-title"), 28., INK));
    panel
        .spawn(Node {
            column_gap: px(26.),
            row_gap: px(18.),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|page| {
            page.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(12.),
                width: px(280.),
                ..default()
            })
            .with_children(|side| {
                mirror(side, assets);
                styles(side, fonts, "look-body", wardrobe.bodies(), &look.body, LookChoice::Body);
                styles(side, fonts, "look-sex", wardrobe.sexes(), &look.sex, LookChoice::Sex);
            });
            page.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(16.),
                flex_basis: px(330.),
                flex_grow: 1.,
                ..default()
            })
            .with_children(|side| {
                swatches(side, fonts, "look-skin", wardrobe.skins(), &look.skin, LookChoice::Skin);
                styles(side, fonts, "look-hair", wardrobe.hairs(&look.body), &look.hair, LookChoice::Hair);
                swatches(
                    side,
                    fonts,
                    "look-hair-color",
                    wardrobe.hair_colors(),
                    &look.hair_color,
                    LookChoice::HairColor,
                );
                let garments = wardrobe.garments(&look.body);
                let choice = garments.len() > 1;
                styles(side, fonts, "look-garment", garments, &look.garment, LookChoice::Garment);
                // The only choice here that people will hold against you. It
                // has its own space, so no button moves when it changes.
                if let Some(effect) = effect.filter(|_| choice) {
                    side.spawn(Node { height: px(66.), ..default() })
                        .with_child(text(fonts, effect, 13., PENCIL));
                }
                swatches(
                    side,
                    fonts,
                    "look-garment-color",
                    wardrobe.garment_colors(),
                    &look.garment_color,
                    LookChoice::GarmentColor,
                );
            });
        });
    panel
        .spawn(Node { column_gap: px(12.), ..default() })
        .with_children(|row| {
            run_button(row, fonts, msg("look-next"), Some(RunAction::ChooseCountry), true);
            chip(row, fonts, msg("look-surprise"), LookChoice::Surprise, false);
            run_button(row, fonts, msg("ui-back"), Some(RunAction::Cancel), false);
        });
}

/// The student on the pavement, with the piece for the map in the corner.
fn mirror(page: &mut ChildSpawnerCommands, assets: Option<&AssetServer>) {
    page.spawn((
        Node {
            width: px(280.),
            height: px(350.),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::End,
            border: UiRect::all(px(4.)),
            border_radius: BorderRadius::all(px(10.)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(TAB),
        BorderColor::all(INK),
        Pickable::IGNORE,
    ))
    .with_children(|frame| {
        if let Some(assets) = assets {
            frame.spawn((
                ImageNode {
                    image_mode: NodeImageMode::Stretch,
                    ..ImageNode::new(assets.load("battle/backgrounds/street.png"))
                },
                Node {
                    position_type: PositionType::Absolute,
                    // Larger than the frame, which clips it.
                    left: px(-190.),
                    top: px(0.),
                    width: px(622.),
                    height: px(350.),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
        // Unseen until the pictures are painted.
        let hidden = || ImageNode { color: Color::NONE, ..default() };
        frame.spawn((
            StudentPortrait(262.),
            hidden(),
            Node { margin: UiRect::bottom(px(16.)), flex_shrink: 0., ..default() },
            Pickable::IGNORE,
        ));
    });
}

fn heading(side: &mut ChildSpawnerCommands, fonts: &Fonts, title: &'static str) {
    side.spawn(bold(fonts, msg(title), 15., TAB));
}

fn swatches(
    side: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    title: &'static str,
    dyes: &[Dye],
    chosen: &str,
    choice: impl Fn(String) -> LookChoice,
) {
    side.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6.), ..default() })
        .with_children(|group| {
            heading(group, fonts, title);
            group
                .spawn(Node { column_gap: px(6.), row_gap: px(6.), flex_wrap: FlexWrap::Wrap, ..default() })
                .with_children(|row| {
                    for dye in dyes {
                        let on = dye.id == chosen;
                        // The ring stays the same size, so nothing moves.
                        row.spawn((
                            choice(dye.id.clone()),
                            Node {
                                width: px(SWATCH),
                                height: px(SWATCH),
                                padding: UiRect::all(px(if on { 3. } else { 5. })),
                                border: UiRect::all(px(3.)),
                                border_radius: BorderRadius::all(px(9.)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(if on { INK } else { Color::NONE }),
                            Hoverable { base: Color::NONE, hover: PAPER_HOVER },
                        ))
                        .with_child((
                            Node {
                                width: percent(100.),
                                height: percent(100.),
                                border: UiRect::all(px(1.)),
                                border_radius: BorderRadius::all(px(5.)),
                                ..default()
                            },
                            BackgroundColor(dye.swatch()),
                            BorderColor::all(INK),
                            Pickable::IGNORE,
                        ));
                    }
                });
        });
}

/// Named choices; with a single one there is nothing to choose.
fn styles(
    side: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    title: &'static str,
    ids: Vec<&str>,
    chosen: &str,
    choice: impl Fn(String) -> LookChoice,
) {
    if ids.len() < 2 {
        return;
    }
    side.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6.), ..default() })
        .with_children(|group| {
            heading(group, fonts, title);
            group
                .spawn(Node { column_gap: px(8.), row_gap: px(8.), flex_wrap: FlexWrap::Wrap, ..default() })
                .with_children(|row| {
                    for id in ids {
                        let name = msg(&format!("{title}-{id}"));
                        chip(row, fonts, name, choice(id.to_string()), id == chosen);
                    }
                });
        });
}

fn chip(row: &mut ChildSpawnerCommands, fonts: &Fonts, name: UiText, choice: LookChoice, on: bool) {
    let base = if on { TAB } else { PAPER_BUTTON };
    row.spawn((
        choice,
        Node {
            padding: UiRect::axes(px(14.), px(10.)),
            border: UiRect::all(px(2.)),
            border_radius: BorderRadius::all(px(6.)),
            ..default()
        },
        BackgroundColor(base),
        BorderColor::all(INK),
        Hoverable { base, hover: if on { TAB } else { PAPER_HOVER } },
    ))
    .with_child(text(fonts, name, 15., if on { Color::WHITE } else { INK }));
}
