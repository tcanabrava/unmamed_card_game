//! Hostile Takeover: opens the game window, or plays in the terminal with
//! `--text`. See `CODEMAP.md` for where everything lives.

use ht_core::assets::{find_assets, time_seed};
use ht_core::cli::Args;
use std::path::Path;

fn main() {
    let args = Args::parse();
    let assets = find_assets(Path::new(env!("CARGO_MANIFEST_DIR")));
    if let Some(directory) = &args.prepare_playtests {
        let data_dir = args.data.clone().unwrap_or_else(|| assets.join("data"));
        match ht_gui::prepare_playtests(&data_dir, directory) {
            Ok(files) => println!(
                "Prepared {} scenarios in {}. Human results remain pending.",
                files.len(),
                directory.display()
            ),
            Err(error) => {
                eprintln!("Could not prepare playtests: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    let data = args.load_data(&assets);
    let seed = args.seed.unwrap_or_else(time_seed);
    if args.text {
        ht_text::run(data, seed, args.auto, args.deck_style);
        return;
    }
    ht_gui::run(
        data,
        seed,
        ht_gui::GuiOptions {
            deck_style: args.deck_style,
            screenshot: args.screenshot,
            bot_steps: args.bot_steps,
            pick_card: args.pick_card,
            inspect_stop: args.inspect_stop,
            travel_to: args.travel_to,
            hover_stop: args.hover_stop,
            roll_movement: args.roll_movement,
            fog: args.fog,
            show_menu: args.show_menu,
            zoom: args.zoom,
            no_map_occlusion: args.no_map_occlusion,
            data_dir: args.data,
            show_run_chooser: args.show_run_chooser,
            show_pile:args.show_pile,
            allow_transit: args.transit,
            save_file: args.save_file,
            resume: args.resume,
            assets,
        },
    );
}
