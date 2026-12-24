//! Leave the fighters on stage for the last word. Rules and rewards have
//! already settled, so skipping or holding this beat only changes playback.
use crate::battle_feedback::BattlePlayback;
use crate::battle_options::Timing;
use crate::prelude::*;
use ht_battle::Side;
use ht_battle_view::{BattleView, ReducedMotion};
use ht_core::game::EncounterResult;

pub(super) const STAMP: f32 = 0.32;

pub(crate) struct Ending {
    result: EncounterResult,
    line: UiText,
    pub age: f32,
    read: f32,
    clicked: bool,
}

impl Ending {
    fn new(result: EncounterResult, enemy: &str) -> Self {
        let line = match result {
            EncounterResult::Fled => msg("verdict-retreat"),
            _ => {
                let key = if result == EncounterResult::Won {
                    "won"
                } else {
                    "lost"
                };
                content("verdict", enemy, key, msg(format!("verdict-default-{key}")))
            }
        };
        Self {
            result,
            line,
            age: 0.,
            read: 0.,
            clicked: false,
        }
    }

    pub fn winner(&self) -> Option<Side> {
        match self.result {
            EncounterResult::Won => Some(Side::Player),
            EncounterResult::Lost => Some(Side::Enemy),
            EncounterResult::Fled => None,
        }
    }

    pub fn entrance(&self) -> f32 {
        (self.age / STAMP).min(1.)
    }

    fn duration(&self, timing: Timing) -> Option<f32> {
        timing.read_seconds.map(|n| {
            if self.result == EncounterResult::Fled {
                1.8
            } else {
                // Reserve time to read two lines, even at the fastest attack speed.
                (n as f32 + 1.).max(2.5)
            }
        })
    }

    fn finished(&mut self, dt: f32, timing: Timing, keys: Option<&ButtonInput<KeyCode>>) -> bool {
        if self.clicked
            || keys
                .is_some_and(|k| k.just_pressed(KeyCode::Space) || k.just_pressed(KeyCode::Enter))
        {
            return true;
        }
        let enter = ((STAMP - self.age) / timing.rate()).clamp(0., dt);
        self.age += dt * timing.rate();
        if !keys.is_some_and(|k| k.pressed(KeyCode::F1)) {
            self.read += dt - enter;
        }
        self.duration(timing)
            .is_some_and(|seconds| self.read >= seconds)
    }
}

impl BattlePlayback {
    pub fn start_ending(&mut self, result: EncounterResult, enemy: &str) {
        self.motion.opening = None;
        self.ending = Some(Ending::new(result, enemy));
    }

    pub fn advance_ending(&mut self, dt: f32, timing: Timing, keys: Option<&ButtonInput<KeyCode>>) {
        if self
            .ending
            .as_mut()
            .is_some_and(|e| e.finished(dt, timing, keys))
        {
            self.ending = None;
        }
    }
}

pub(crate) fn map_visible(playback: Res<BattlePlayback>) -> bool {
    !playback.busy()
}

#[derive(Component)]
pub(crate) struct Verdict {
    size: Vec2,
}

pub(crate) fn confirm(
    mut presses: MessageReader<PointerPress>,
    panels: Query<(), With<Verdict>>,
    mut playback: ResMut<BattlePlayback>,
) {
    for press in presses.read() {
        if press.button == PointerButton::Primary
            && panels.contains(press.entity)
            && let Some(ending) = &mut playback.ending
        {
            ending.clicked = true;
        }
    }
}

fn stamp(ending: &Ending, reduced: bool) -> UiTransform {
    let progress = if reduced { 1. } else { ending.entrance() };
    let lift = (1. - progress).powi(3);
    UiTransform {
        translation: Val2::px(0., -42. * lift),
        scale: Vec2::splat(1. + 0.38 * lift - 0.06 * (progress * std::f32::consts::PI).sin()),
        rotation: Rot2::degrees(-7. * lift),
    }
}

pub(crate) fn show(
    mut commands: Commands,
    playback: Res<BattlePlayback>,
    view: Res<BattleView>,
    fonts: Res<Fonts>,
    reduced: Res<ReducedMotion>,
    options: Res<crate::battle_options::BattleOptions>,
    mut panels: Query<(&ChildOf, &Verdict, &mut UiTransform)>,
) {
    let current = playback.ending.as_ref().zip(view.stage.as_ref());
    for (parent, panel, mut pose) in &mut panels {
        if let Some((ending, stage)) = current
            && panel.size == stage.size
        {
            *pose = stamp(ending, reduced.0);
            return;
        }
        commands.entity(parent.parent()).despawn();
    }
    let Some((ending, stage)) = current else {
        return;
    };
    let (title, color) = match ending.result {
        EncounterResult::Won => ("battle-result-victory", GOLD),
        EncounterResult::Lost => ("battle-result-defeat", Color::srgb(1., 0.37, 0.37)),
        EncounterResult::Fled => ("battle-result-retreat", Color::srgb(0.43, 0.88, 1.)),
    };
    let width = (stage.size.x * 0.39).min(490.);
    let height = stage.actor_height(1.);
    let center = stage.top + stage.size.y - stage.ground_offset() - height * 0.40;
    let size = (width / 9.).min(height * 0.16).clamp(30., 52.);
    let ink = Color::srgb(0.065, 0.035, 0.13);
    // Keep the fan in place while making it clear the fight has ended.
    let shade = commands
        .spawn((
            GlobalZIndex(960),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_bottom(vec![
                ColorStop::px(
                    ink.with_alpha(0.),
                    stage.top + stage.size.y - stage.ground_offset(),
                ),
                ColorStop::percent(ink.with_alpha(0.65), 82.),
                ColorStop::percent(ink.with_alpha(0.85), 100.),
            ])),
        ))
        .id();
    commands
        .spawn((
            ChildOf(shade),
            Verdict { size: stage.size },
            stamp(ending, reduced.0),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(center - size * 1.55),
                left: Val::Px((stage.size.x - width) / 2.),
                width: Val::Px(width),
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                padding: UiRect::vertical(Val::Px(6.)),
                border: UiRect::vertical(Val::Px(3.)),
                ..default()
            },
            BorderColor::all(color),
            BackgroundColor(ink.with_alpha(0.97)),
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(16.),
                        ..default()
                    },
                    BackgroundColor(color),
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    let diamond = || {
                        (
                            Node {
                                width: Val::Px(10.),
                                height: Val::Px(10.),
                                ..default()
                            },
                            UiTransform::from_rotation(Rot2::degrees(45.)),
                            BackgroundColor(ink),
                            Pickable::IGNORE,
                        )
                    };
                    row.spawn(diamond());
                    row.spawn(bold(&fonts, msg(title), size, ink));
                    row.spawn(diamond());
                });
            panel.spawn((
                bold(
                    &fonts,
                    ending.line.clone(),
                    (width * 0.046).clamp(15., 21.),
                    TEXT,
                ),
                TextLayout::justify(Justify::Center),
                Node {
                    margin: UiRect::axes(Val::Px(14.), Val::Px(10.)),
                    ..default()
                },
            ));
            if ending.duration(options.timing).is_none() {
                panel.spawn(bold(&fonts, msg("ux-dice-continue"), 14., color));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_core::game::EncounterResult::{Fled, Lost, Won};

    #[test]
    fn each_opponent_has_a_unique_last_word_for_both_results() {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let mut lines = BTreeSet::new();
        for enemy in data
            .enemies
            .keys()
            .map(String::as_str)
            .chain(["flatmate", "hostel", "hotel"])
        {
            for result in [Won, Lost] {
                let line = Ending::new(result, enemy).line.english();
                assert_ne!(
                    line,
                    Ending::new(result, "custom").line.english(),
                    "{enemy}"
                );
                assert!(!line.contains('⟦') && !line.trim().is_empty());
                assert!(lines.insert(line), "duplicate verdict for {enemy}");
            }
        }
        assert!(Ending::new(Fled, "police").winner().is_none());
    }

    #[test]
    fn speed_only_changes_the_stamp_and_holding_does_not_skip_the_line() {
        for speed_percent in [50, 75, 100, 150] {
            let timing = Timing {
                speed_percent,
                read_seconds: Some(2),
            };
            let mut keys = ButtonInput::default();
            let mut ending = Ending::new(Won, "landlord");
            keys.press(KeyCode::F1);
            assert!(!ending.finished(10., timing, Some(&keys)));
            assert_eq!(ending.entrance(), 1.);
            keys.release(KeyCode::F1);
            assert!(!ending.finished(2.9, timing, Some(&keys)));
            assert!(ending.finished(0.11, timing, Some(&keys)));
        }
        let mut ending = Ending::new(Lost, "landlord");
        let timing = Timing {
            read_seconds: None,
            ..default()
        };
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::Space);
        keys.clear();
        assert!(!ending.finished(60., timing, Some(&keys)));
        keys.press(KeyCode::Enter);
        assert!(ending.finished(0., timing, Some(&keys)));
    }
}
