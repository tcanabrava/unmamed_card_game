//! Run `cargo run --release -p ht_battle_view --example mock_battle` for practice.
//! Supply a JSON fixture to exercise a scripted dialog instead.
use bevy::prelude::*;
use ht_battle_view::{
    BattleAction, BattleDialog, BattleImpact, BattleInputSystems, BattleOutcome, BattleView,
    BattleViewPlugin, BattleViewSystems, DialogText, FeedbackTheme,
    mock::{MockBattle, MockScenario},
};
use std::path::PathBuf;
#[derive(Resource)]
struct Source {
    path: PathBuf,
    error: Option<String>,
}
fn usage_error(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2)
}
fn main() {
    let mut path = None;
    let mut check = false;
    let mut assets = None;
    let mut enemy = None;
    let mut hand = None;
    let mut deck = None;
    let mut season = None;
    let mut seed = None;
    let mut screenshot = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--season" => {
                let id = args
                    .next()
                    .unwrap_or_else(|| usage_error("--season needs a season"));
                season = Some(id.parse().unwrap_or_else(|e: String| usage_error(&e)));
            }
            "--course" | "--deck" => {
                let id = args
                    .next()
                    .unwrap_or_else(|| usage_error("Specify a bachelor course"));
                deck = Some(id.parse().unwrap_or_else(|e: String| usage_error(&e)));
            }
            "--hand" => {
                hand = Some(
                    args.next()
                        .unwrap_or_else(|| usage_error("--hand needs comma-separated card IDs")),
                );
            }
            "--enemy" => {
                enemy = Some(
                    args.next()
                        .unwrap_or_else(|| usage_error("--enemy needs an opponent ID")),
                )
            }
            "--seed" => {
                seed = Some(
                    args.next()
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or_else(|| usage_error("--seed needs a nonnegative integer")),
                )
            }
            "--screenshot" => {
                screenshot = Some(
                    args.next()
                        .unwrap_or_else(|| usage_error("--screenshot needs a path")),
                )
            }
            "--assets" => {
                assets = Some(PathBuf::from(args.next().unwrap_or_else(|| {
                    eprintln!("--assets needs a directory");
                    std::process::exit(2)
                })))
            }
            "--help" | "-h" => {
                println!(
                    "mock_battle [--assets DIR] [--check] [--enemy ID] [--season summer|winter|spring|autumn] [--course liberal-arts|law|computer-science|social-work] [--seed N] [--hand ID,ID,ID,ID,ID] [--screenshot FILE]\nLeft/Right: switch opponents, S: switch seasons, D: switch courses, N: new deal, Backspace: replay, R: reload data, Escape: quit\n\nStoryboard mode: mock_battle [--check] [--assets DIR] FILE.json\nR: reload JSON, retaining the last valid mock on error\nBackspace: reset; Escape: quit"
                );
                return;
            }
            _ if !arg.starts_with('-') && path.is_none() => path = Some(PathBuf::from(arg)),
            _ => {
                eprintln!("Unexpected argument: {arg}");
                std::process::exit(2);
            }
        }
    }
    let assets =
        assets.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
    let Some(path) = path else {
        if let Err(error) = ht_gui::run_practice(
            assets,
            enemy.unwrap_or_else(|| "bad_professor".into()),
            seed.unwrap_or(1867),
            hand,
            deck.unwrap_or_default(),
            season.unwrap_or_default(),
            check,
            screenshot,
        ) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    };
    if season.is_some()
        || deck.is_some()
        || hand.is_some()
        || enemy.is_some()
        || seed.is_some()
        || screenshot.is_some()
    {
        usage_error(
            "--season, --course, --hand, --enemy, --seed and --screenshot are for playable battles only",
        );
    }
    let scenario = match MockScenario::load(&path) {
        Ok(scenario) => scenario,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    if check {
        println!(
            "Valid mock: {} ({} states)",
            scenario.title,
            scenario.states.len()
        );
        return;
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: assets.to_string_lossy().into_owned(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: format!("Battle mock — {}", scenario.title),
                        resolution: (1000u32, 800u32).into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(BattleViewPlugin)
        .insert_resource(ClearColor(Color::srgb(0.025, 0.03, 0.045)))
        .insert_resource(MockBattle::new(scenario).expect("validated scenario"))
        .insert_resource(Source { path, error: None })
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Camera2d, IsDefaultUiCamera));
        })
        .add_systems(
            Update,
            preview.after(BattleInputSystems).before(BattleViewSystems),
        )
        .run();
}
fn preview(
    mut battle: ResMut<MockBattle>,
    mut source: ResMut<Source>,
    keys: Res<ButtonInput<KeyCode>>,
    mut events: MessageReader<BattleAction>,
    mut dialog: ResMut<BattleDialog>,
    window: Single<&Window>,
    mut exit: MessageWriter<AppExit>,
    mut impacts: MessageWriter<BattleImpact>,
    mut outcomes: MessageWriter<BattleOutcome>,
    mut stage: ResMut<BattleView>,
    mut theme: ResMut<FeedbackTheme>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        match MockScenario::load(&source.path).and_then(|scenario| battle.replace(scenario)) {
            Ok(()) => source.error = None,
            Err(error) => {
                warn!("{error}");
                source.error = Some(error);
            }
        }
    }
    if keys.just_pressed(KeyCode::Backspace) {
        battle.reset();
    }
    for event in events.read() {
        let previous = battle.state().to_owned();
        let feedback = battle.feedback(*event);
        if battle.act(*event) {
            if let Some(feedback) = feedback {
                outcomes.write(BattleOutcome {
                    duration: 3.2,
                    title: feedback.title,
                    detail: feedback.detail,
                    positive: feedback.positive,
                });
                for impact in feedback.impacts {
                    impacts.write(BattleImpact {
                        target: impact.target,
                        amount: impact.amount,
                        label: impact.label,
                        harmful: impact.harmful,
                    });
                }
            }
            info!("Action {}: {previous} → {}", event.action, battle.state());
        }
    }
    let size = Vec2::new(window.width(), window.height());
    stage.stage = battle.stage(size);
    theme.viewport = size;
    theme.top = 0.;
    let mut next = battle.dialog(
        Vec2::new(window.width(), window.height()),
        default(),
        default(),
    );
    next.footer.push(DialogText {
        text: "R: reload · Backspace: reset · Escape: quit".into(),
        size: 12.,
        color: Color::srgb(0.7, 0.7, 0.7),
        bold: false,
    });
    if let Some(error) = &source.error {
        next.details.push(DialogText {
            text: format!("Reload failed (last valid mock retained): {error}"),
            size: 12.,
            color: Color::srgb(1., 0.35, 0.35),
            bold: false,
        });
    }
    dialog.0 = Some(next);
}
