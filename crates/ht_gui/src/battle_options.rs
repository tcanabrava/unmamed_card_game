//! Shared battle presentation preferences, independent of the current run.
use crate::prelude::*;
use bevy::picking::hover::Hovered;
use ht_battle_view::{BattleDialog, BattleInputSystems, BattleViewSystems, FeedbackTheme};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const SPEEDS: [u16; 4] = [50, 75, 100, 150];
const HOLDS: [Option<u8>; 5] = [Some(1), Some(2), Some(3), Some(5), None];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Timing {
    pub speed_percent: u16,
    /// None keeps each card centered until the player acknowledges it.
    pub read_seconds: Option<u8>,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            speed_percent: 75,
            read_seconds: Some(2),
        }
    }
}

impl Timing {
    pub fn rate(self) -> f32 {
        self.speed_percent as f32 / 100.
    }

    fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .filter(|t| SPEEDS.contains(&t.speed_percent) && HOLDS.contains(&t.read_seconds))
            .unwrap_or_default()
    }

    fn save(self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(&self)?)
    }
}

#[derive(Resource, Default)]
pub(crate) struct BattleOptions {
    pub timing: Timing,
    pub open: bool,
    pub block_input: bool,
    save_failed: bool,
    path: PathBuf,
}

fn controls_enabled(options: Res<BattleOptions>) -> bool {
    !options.block_input
}

pub(crate) struct BattleOptionsPlugin(pub PathBuf);

impl Default for BattleOptionsPlugin {
    fn default() -> Self {
        Self(SaveSession::default_path().with_file_name("battle-options.json"))
    }
}

impl Plugin for BattleOptionsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(BattleOptions {
            timing: Timing::load(&self.0),
            path: self.0.clone(),
            ..default()
        })
        .configure_sets(Update, UiStage::Input.run_if(controls_enabled))
        .add_systems(
            Update,
            (
                input,
                crate::enemy_card::confirm,
                crate::battle_ending::confirm,
                crate::battle_rehearsal::input,
            )
                .chain()
                .before(UiStage::Input)
                .before(BattleInputSystems),
        )
        .add_systems(Update, (render, highlight).chain().after(BattleViewSystems));
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Choice {
    Toggle,
    Speed(u16),
    Hold(Option<u8>),
}

fn input(
    mut options: ResMut<BattleOptions>,
    mut theme: ResMut<FeedbackTheme>,
    dialog: Res<BattleDialog>,
    keys: Res<ButtonInput<KeyCode>>,
    mut presses: MessageReader<PointerPress>,
    buttons: Query<&Choice>,
    piles: Option<Res<PileBrowser>>,
    chooser: Option<Res<RunChooser>>,
    presentation: Option<Res<Presentation>>,
) {
    let available = dialog.0.as_ref().is_some_and(|d| d.scene.is_some())
        && !presentation.is_some_and(|p| p.busy())
        && !piles.is_some_and(|p| p.open.is_some())
        && !chooser.is_some_and(|c| c.open);
    let click = presses
        .read()
        .filter(|press| press.button == PointerButton::Primary)
        .find_map(|press| buttons.get(press.entity).ok().copied());
    let was_open = options.open;
    let mut timing = options.timing;
    if !available {
        options.open = false;
    } else if keys.just_pressed(KeyCode::F6) || click == Some(Choice::Toggle) {
        options.open = !was_open;
    } else if was_open {
        if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::Enter) {
            options.open = false;
        } else {
            match click {
                Some(Choice::Speed(n)) => timing.speed_percent = n,
                Some(Choice::Hold(n)) => timing.read_seconds = n,
                _ => {}
            }
            // Keyboard users can adjust either row without cycling focus.
            step(
                &keys,
                KeyCode::ArrowLeft,
                KeyCode::ArrowRight,
                &SPEEDS,
                &mut timing.speed_percent,
            );
            step(
                &keys,
                KeyCode::ArrowDown,
                KeyCode::ArrowUp,
                &HOLDS,
                &mut timing.read_seconds,
            );
        }
    }
    if timing != options.timing {
        options.timing = timing;
        options.save_failed = timing
            .save(&options.path)
            .inspect_err(|err| warn!("Cannot save battle options: {err}"))
            .is_err();
    }
    // Consume the closing key too, especially Esc in practice and Enter in Routes.
    options.block_input = was_open || options.open;
    theme.animation_speed = if options.open { 0. } else { timing.rate() };
}

fn step<T: Copy + PartialEq>(
    keys: &ButtonInput<KeyCode>,
    less: KeyCode,
    more: KeyCode,
    values: &[T],
    value: &mut T,
) {
    let index = values.iter().position(|v| v == value).unwrap_or_default();
    if keys.just_pressed(less) {
        *value = values[index.saturating_sub(1)];
    } else if keys.just_pressed(more) {
        *value = values[(index + 1).min(values.len() - 1)];
    }
}

#[derive(Component)]
struct OptionsRoot;

const INK: Color = Color::srgb(0.055, 0.045, 0.13);
const TEAL: Color = Color::srgb(0.16, 0.92, 0.83);

fn render(
    mut commands: Commands,
    dialog: Res<BattleDialog>,
    options: Res<BattleOptions>,
    roots: Query<Entity, With<OptionsRoot>>,
    mut previous: Local<Option<(bool, bool)>>,
) {
    let scene = dialog.0.as_ref().filter(|d| d.scene.is_some());
    let state = scene.map(|_| (options.open, options.save_failed));
    if *previous == state {
        return;
    }
    *previous = state;
    for root in &roots {
        commands.entity(root).despawn();
    }
    let Some(hud) = scene else { return };
    let fonts = Fonts {
        regular: hud.regular.clone(),
        bold: hud.bold.clone(),
    };
    if !options.open {
        commands
            .spawn((
                OptionsRoot,
                GlobalZIndex(70),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(18),
                    bottom: px(154),
                    width: px(104),
                    ..default()
                },
            ))
            .with_children(|row| choice(row, &fonts, Choice::Toggle, msg("battle-options-button")));
        return;
    }
    commands
        .spawn((
            OptionsRoot,
            GlobalZIndex(800),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.01, 0.06, 0.76)),
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    Node {
                        width: px(430),
                        max_width: percent(96),
                        padding: UiRect::all(px(24)),
                        border: UiRect::top(px(4)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(12),
                        ..default()
                    },
                    BackgroundColor(INK),
                    BorderColor::all(GOLD),
                ))
                .with_children(|panel| {
                    panel.spawn(bold(&fonts, msg("battle-options-title"), 23., GOLD));
                    panel.spawn(bold(&fonts, msg("battle-options-speed"), 16., TEXT));
                    panel
                        .spawn(Node {
                            column_gap: px(8),
                            ..default()
                        })
                        .with_children(|row| {
                            for n in SPEEDS {
                                choice(
                                    row,
                                    &fonts,
                                    Choice::Speed(n),
                                    format!("{}×", n as f32 / 100.).into(),
                                );
                            }
                        });
                    panel.spawn(bold(&fonts, msg("battle-options-read"), 16., TEXT));
                    panel
                        .spawn(Node {
                            column_gap: px(8),
                            ..default()
                        })
                        .with_children(|row| {
                            for n in HOLDS {
                                let label = match n {
                                    Some(seconds) => format!("{seconds} s").into(),
                                    None => msg("battle-options-wait"),
                                };
                                choice(row, &fonts, Choice::Hold(n), label);
                            }
                        });
                    panel.spawn(text(&fonts, msg("battle-quick-tip"), 13., TEXT));
                    if options.save_failed {
                        panel.spawn(text(&fonts, msg("battle-options-session"), 14., GOLD));
                    }
                    panel
                        .spawn(Node {
                            margin: UiRect::top(px(6)),
                            ..default()
                        })
                        .with_children(|row| {
                            choice(row, &fonts, Choice::Toggle, msg("battle-options-resume"));
                        });
                });
        });
}

fn choice(row: &mut ChildSpawnerCommands, fonts: &Fonts, action: Choice, label: UiText) {
    row.spawn((
        action,
        Hovered::default(),
        Node {
            flex_grow: 1.,
            flex_basis: px(0),
            height: px(36),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(5)),
            ..default()
        },
        BackgroundColor(INK),
        BorderColor::all(GOLD),
    ))
    .with_child((
        bold(
            fonts,
            label,
            if action == Choice::Toggle { 14. } else { 16. },
            TEXT,
        ),
        TextLayout::new(Justify::Center, bevy::text::LineBreak::WordOrCharacter),
        Node {
            width: percent(100),
            ..default()
        },
    ));
}

fn highlight(
    options: Res<BattleOptions>,
    mut buttons: Query<(&Choice, &Hovered, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (action, hover, mut background, mut border) in &mut buttons {
        let active = match action {
            Choice::Toggle => false,
            Choice::Speed(n) => *n == options.timing.speed_percent,
            Choice::Hold(n) => *n == options.timing.read_seconds,
        };
        background.0 = if active {
            Color::srgb(0.03, 0.35, 0.32)
        } else if hover.get() {
            BUTTON_HOVER
        } else {
            Color::srgb(0.1, 0.1, 0.19)
        };
        *border = BorderColor::all(if hover.get() || *action == Choice::Toggle {
            GOLD
        } else if active {
            TEAL
        } else {
            BUTTON_HOVER
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_is_saved_outside_a_run_and_invalid_values_fall_back() {
        let path = std::env::temp_dir().join(format!("ht-speed-test-{}.json", std::process::id()));
        for speed_percent in SPEEDS {
            for read_seconds in HOLDS {
                let timing = Timing {
                    speed_percent,
                    read_seconds,
                };
                timing.save(&path).unwrap();
                assert_eq!(Timing::load(&path), timing);
            }
        }
        for invalid in ["{", r#"{"speed_percent":0}"#, r#"{"read_seconds":0}"#] {
            std::fs::write(&path, invalid).unwrap();
            assert_eq!(Timing::load(&path), Timing::default());
        }
        std::fs::remove_file(&path).unwrap();
        assert_eq!(Timing::load(&path), Timing::default());
    }
}
