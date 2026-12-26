//! The Final Exam on the battle stage: how far along it is in chips like a
//! fighter's, the question on paper and the answers where the hand lies.
use crate::prelude::*;
use ht_core::game::Exam;

/// How the last answer went.
#[derive(Clone, Debug, PartialEq)]
enum Verdict {
    Nod,
    Frown,
    /// It never happened; this did.
    Wrong(String),
}

/// The exam as the player knows it. The rules settle an answer at once, so
/// this stays behind until the die has shown the result.
#[derive(Resource, Default)]
pub(crate) struct ExamView {
    shown: Option<Exam>,
    verdict: Option<Verdict>,
    /// The roll that was on record when `shown` was asked.
    roll: Option<u64>,
    waiting: bool,
}

impl ExamView {
    /// A roll still hides what comes next, perhaps the end of the run.
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    fn update(&mut self, game: &Game, rolling: bool) {
        self.waiting = rolling && self.shown.is_some();
        if self.waiting {
            return;
        }
        let Phase::FinalExam(exam) = &game.phase else {
            *self = default();
            return;
        };
        let roll = game.dice_roll.as_ref().map(|r| r.sequence);
        match &self.shown {
            Some(last) if exam.patience == last.patience => {
                if exam.question == last.question && exam.resolve == last.resolve {
                    return;
                }
                self.verdict = None;
            }
            Some(last) if exam.patience == last.patience - 1 => {
                self.verdict = Some(if exam.resolve < last.resolve {
                    Verdict::Nod
                } else if roll != self.roll {
                    Verdict::Frown
                } else {
                    Verdict::Wrong(last.answer().to_owned())
                });
            }
            _ => self.verdict = None,
        }
        self.shown = Some(exam.clone());
        self.roll = roll;
    }
}

pub(crate) fn follow(
    state: Res<UiState>,
    presentation: Option<Res<Presentation>>,
    mut view: ResMut<ExamView>,
) {
    if view.shown.is_none() && !matches!(state.game.phase, Phase::FinalExam(_)) {
        return;
    }
    let rolling = presentation.is_some_and(|p| p.pending(&state.game));
    view.update(&state.game, rolling);
}

#[derive(Component)]
pub(crate) struct ExamRoot;

const CHIP: Color = Color::srgb(0.075, 0.12, 0.18);
const OFF: Color = Color::srgb(0.24, 0.29, 0.37);

pub(crate) fn render(
    mut commands: Commands,
    state: Res<UiState>,
    view: Res<ExamView>,
    playback: Res<crate::battle_feedback::BattlePlayback>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    roots: Query<Entity, With<ExamRoot>>,
    mut previous: Local<String>,
) {
    let Some(fonts) = fonts else { return };
    // The questions start once the curtain has opened on the Jury.
    let exam = view
        .shown
        .as_ref()
        .filter(|_| !playback.transition.covering());
    let size = Vec2::new(window.width(), window.height());
    let key = format!("{:?}", (state.game.seed, exam, &view.verdict, size));
    if *previous == key {
        return;
    }
    *previous = key;
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    let Some(exam) = exam else { return };
    let cfg = &state.data.config.final_exam;
    commands
        .spawn((
            ExamRoot,
            GlobalZIndex(9),
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            let left = exam.patience.max(0);
            progress(
                root,
                &fonts,
                size,
                true,
                msg("exam-questions-left").arg("count", left),
                (left, cfg.patience),
                GOLD,
            );
            let convinced = (cfg.resolve - exam.resolve).clamp(0, cfg.resolve);
            progress(
                root,
                &fonts,
                size,
                false,
                msg("exam-convinced")
                    .arg("count", convinced)
                    .arg("total", cfg.resolve),
                (convinced, cfg.resolve),
                GOOD,
            );
            question(root, &fonts, &state, exam, view.verdict.as_ref(), size);
            answers(root, &fonts, &state.game, exam, size);
        });
}

/// A chip in an upper corner, in the place of a fighter's health.
fn progress(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    size: Vec2,
    left: bool,
    label: UiText,
    (on, total): (i32, i32),
    color: Color,
) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(11),
            left: if left { px(16) } else { Val::Auto },
            right: if left { Val::Auto } else { px(16) },
            width: px((size.x * 0.24).clamp(150., 320.)),
            flex_direction: FlexDirection::Column,
            align_items: if left {
                AlignItems::Start
            } else {
                AlignItems::End
            },
            row_gap: px(6),
            padding: UiRect::axes(px(14), px(8)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(17)),
            ..default()
        },
        BackgroundColor(CHIP),
        BorderColor::all(INK),
        MapUiBlocker,
    ))
    .with_children(|chip| {
        chip.spawn(bold(fonts, label, 16., TEXT));
        chip.spawn((
            Node {
                width: percent(100),
                column_gap: px(5),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for i in 0..total {
                // Fill from the outer edge, like the health of both fighters.
                let i = if left { i } else { total - 1 - i };
                row.spawn((
                    Node {
                        flex_grow: 1.,
                        height: px(9),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(if i < on { color } else { OFF }),
                    Pickable::IGNORE,
                ));
            }
        });
    });
}

fn question(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    exam: &Exam,
    verdict: Option<&Verdict>,
    size: Vec2,
) {
    let cfg = &state.data.config.final_exam;
    let width = (size.x * 0.44).min(620.);
    let centered = || TextLayout::justify(Justify::Center);
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(11),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        row.spawn((
            Node {
                width: px(width),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(8),
                padding: UiRect::axes(px(20), px(12)),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            framed(),
            MapUiBlocker,
        ))
        .with_children(|paper| {
            paper.spawn(bold(fonts, msg("exam-name").fallback(&cfg.name), 14., TAB));
            let words = msg("quoted-text").arg("text", memory_text(&state.game, &exam.question));
            paper.spawn((
                bold(fonts, words, (size.x / 53.).clamp(20., 26.), INK),
                centered(),
            ));
            let (line, color) = match verdict {
                None => (
                    msg("ui-only-one-of-these-really-happened-do-you-remember"),
                    PENCIL,
                ),
                Some(Verdict::Nod) => (msg("exam-verdict-nod"), GOOD_INK),
                Some(Verdict::Frown) => (msg("exam-verdict-frown"), GOLD_INK),
                Some(Verdict::Wrong(truth)) => (
                    msg("exam-verdict-wrong").arg("answer", memory_text(&state.game, truth)),
                    BAD_INK,
                ),
            };
            paper.spawn((bold(fonts, line, 14., color), centered()));
        });
    });
}

fn answers(root: &mut ChildSpawnerCommands, fonts: &Fonts, game: &Game, exam: &Exam, size: Vec2) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            // Between the two piles.
            left: px(130),
            right: px(130),
            bottom: px(22),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Stretch,
            column_gap: px(14),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        for (i, answer) in exam.options.iter().enumerate() {
            row.spawn((
                Node {
                    flex_basis: px(0),
                    flex_grow: 1.,
                    max_width: px(380),
                    min_height: px(118),
                    column_gap: px(12),
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(px(14), px(12)),
                    border: UiRect::all(px(3)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                framed(),
                UiAction::Answer(i),
                Hoverable {
                    base: CARD_FACE,
                    hover: PAPER_HOVER,
                },
                MapUiBlocker,
            ))
            .with_children(|card| {
                card.spawn((
                    Node {
                        width: px(32),
                        height: px(32),
                        flex_shrink: 0.,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(px(7)),
                        ..default()
                    },
                    BackgroundColor(TAB),
                    Pickable::IGNORE,
                ))
                .with_child(bold(fonts, (i + 1).to_string(), 18., Color::WHITE));
                card.spawn((
                    bold(
                        fonts,
                        memory_text(game, answer),
                        (size.x / 75.).clamp(14., 18.),
                        INK,
                    ),
                    Node {
                        flex_shrink: 1.,
                        ..default()
                    },
                ));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exam() -> Game {
        let data = GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let mut game = Game::new(Arc::new(data.unwrap()), 7);
        game.start_exam();
        game
    }

    fn right(game: &Game) -> usize {
        let Phase::FinalExam(exam) = &game.phase else {
            panic!("no exam")
        };
        exam.options
            .iter()
            .position(|o| o == exam.answer())
            .unwrap()
    }

    #[test]
    fn the_result_waits_for_the_die() {
        let mut game = exam();
        let mut view = ExamView::default();
        view.update(&game, false);
        assert!(view.verdict.is_none());
        let before = view.shown.as_ref().unwrap().patience;
        game.exam_answer(right(&game)).unwrap();
        view.update(&game, true);
        assert!(view.waiting() && view.verdict.is_none());
        assert_eq!(view.shown.as_ref().unwrap().patience, before);
        view.update(&game, false);
        assert!(!view.waiting());
        assert!(matches!(view.verdict, Some(Verdict::Nod | Verdict::Frown)));
        assert_eq!(view.shown.as_ref().unwrap().patience, before - 1);
    }

    #[test]
    fn a_wrong_answer_tells_what_did_happen() {
        let mut game = exam();
        let mut view = ExamView::default();
        view.update(&game, false);
        let index = right(&game);
        let truth = view.shown.as_ref().unwrap().answer().to_owned();
        game.exam_answer((index + 1) % 3).unwrap();
        view.update(&game, false);
        assert_eq!(view.verdict, Some(Verdict::Wrong(truth)));
    }
}
