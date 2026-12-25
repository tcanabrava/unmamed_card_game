//! Command-line options shared by the game binaries.

use crate::GameData;
use std::path::PathBuf;
use std::sync::Arc;

pub const USAGE: &str = "\
Usage: hostile_takeover [options]
  --seed N          replay a specific game
  --course ID       liberal-arts, law, computer-science or social-work
  --data DIR        load game data from DIR (default: assets/data)
  --difficulty LEVEL easy (50), normal (100), hard (150) buildings
  --text            play in the terminal instead of the window
  --auto            watch a bot play (in the terminal)
  --no-map-occlusion disable ambient occlusion on the map
Developer options (window only):
  --prepare-playtests DIR write GUI scenario saves and exit
  --save-file FILE  GUI save slot (default: user state directory)
  --resume          resume the GUI save slot
  --transit         start with walking + transit routing
  --show-pile PILE   preview draw or discard browser (window)
  --show-run-chooser open the new-run dialog (UI previews)
  --screenshot FILE save a screenshot after start-up, then quit
  --bot-steps N     let the bot make N moves first
  --pick-card N     start with hand card N lifted out of the fan
  --inspect-stop ID open a stop inspection (for UI screenshots)
  --travel-to ID    play the walk to a stop once (for UI screenshots)
  --hover-stop ID   show a stop's tooltip (for UI screenshots)
  --roll-movement   roll the movement die once (for UI screenshots)
  --fog             hide unexplored ground for this session
  --show-menu       start with the menu open (for UI screenshots)
  --zoom Z          start with camera zoom Z (1 = 1:1, bigger = further away)";

#[derive(Debug, Default)]
pub struct Args {
    pub seed: Option<u64>,
    pub deck_style: crate::game::DeckStyle,
    pub difficulty: Option<String>,
    pub show_run_chooser: bool,
    pub show_pile: Option<String>,
    pub transit: bool,
    pub save_file: Option<PathBuf>,
    pub prepare_playtests: Option<PathBuf>,
    pub resume: bool,
    pub data: Option<PathBuf>,
    pub text: bool,
    pub auto: bool,
    pub screenshot: Option<String>,
    pub bot_steps: usize,
    pub pick_card: Option<usize>,
    pub inspect_stop: Option<String>,
    pub travel_to: Option<String>,
    pub hover_stop: Option<String>,
    pub roll_movement: bool,
    pub fog: bool,
    pub show_menu: bool,
    pub zoom: Option<f32>,
    pub no_map_occlusion: bool,
}

impl Args {
    /// Parses `std::env::args()`. Prints usage and exits on `--help` or errors.
    pub fn parse() -> Self {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1);
        while let Some(arg) = it.next() {
            let mut value = |name: &str| {
                it.next().unwrap_or_else(|| {
                    eprintln!("{name} needs a value\n\n{USAGE}");
                    std::process::exit(2)
                })
            };
            let bad = |name: &str| -> ! {
                eprintln!("bad value for {name}\n\n{USAGE}");
                std::process::exit(2)
            };
            match arg.as_str() {
                "--course" | "--deck" => {
                    a.deck_style = value(&arg).parse().unwrap_or_else(|_| bad(&arg));
                }
                "--seed" => {
                    a.seed = Some(value("--seed").parse().unwrap_or_else(|_| bad("--seed")))
                }
                "--difficulty" => {
                    let v = value("--difficulty");
                    if !["easy", "normal", "hard"].contains(&v.as_str()) {
                        bad("--difficulty");
                    }
                    a.difficulty = Some(v);
                }
                "--data" => a.data = Some(PathBuf::from(value("--data"))),
                "--prepare-playtests" => {
                    a.prepare_playtests = Some(PathBuf::from(value("--prepare-playtests")))
                }
                "--save-file" => a.save_file = Some(PathBuf::from(value("--save-file"))),
                "--resume" => a.resume = true,
                "--transit" => a.transit = true,
                "--show-pile" => {
                    let pile = value("--show-pile");
                    if !["draw", "discard"].contains(&pile.as_str()) {
                        bad("--show-pile");
                    }
                    a.show_pile = Some(pile);
                }
                "--show-run-chooser" => a.show_run_chooser = true,
                "--text" => a.text = true,
                "--auto" => {
                    a.auto = true;
                    a.text = true;
                }
                "--inspect-stop" => a.inspect_stop = Some(value("--inspect-stop")),
                "--travel-to" => a.travel_to = Some(value("--travel-to")),
                "--fog" => a.fog = true,
                "--show-menu" => a.show_menu = true,
                "--roll-movement" => a.roll_movement = true,
                "--hover-stop" => a.hover_stop = Some(value("--hover-stop")),
                "--screenshot" => a.screenshot = Some(value("--screenshot")),
                "--bot-steps" => {
                    a.bot_steps = value("--bot-steps")
                        .parse()
                        .unwrap_or_else(|_| bad("--bot-steps"))
                }
                "--pick-card" => {
                    a.pick_card = Some(
                        value("--pick-card")
                            .parse()
                            .unwrap_or_else(|_| bad("--pick-card")),
                    )
                }
                "--no-map-occlusion" => a.no_map_occlusion = true,
                "--zoom" => {
                    a.zoom = Some(value("--zoom").parse().unwrap_or_else(|_| bad("--zoom")))
                }
                "-h" | "--help" => {
                    println!("{USAGE}");
                    std::process::exit(0)
                }
                other => {
                    eprintln!("Unknown argument: {other}\n\n{USAGE}");
                    std::process::exit(2)
                }
            }
        }
        a
    }

    /// Loads the game data, printing every problem and exiting if it is broken.
    pub fn load_data(&self, assets: &std::path::Path) -> Arc<GameData> {
        let dir = self.data.clone().unwrap_or_else(|| assets.join("data"));
        match GameData::load_difficulty(&dir, self.difficulty.as_deref().unwrap_or("normal")) {
            Ok(d) => Arc::new(d),
            Err(errs) => {
                eprintln!("Could not load game data from '{}':", dir.display());
                for e in errs {
                    eprintln!("  - {e}");
                }
                std::process::exit(1)
            }
        }
    }
}
