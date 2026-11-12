//! Hostile Takeover: opens the game window, or plays in the terminal with
//! `--text`. See `CODEMAP.md` for where everything lives.

use ht_core::assets::{find_assets, time_seed};
use ht_core::cli::Args;
use std::path::Path;

fn main() {
    let args = Args::parse();
    let assets = find_assets(Path::new(env!("CARGO_MANIFEST_DIR")));
    let data = args.load_data(&assets);
    let seed = args.seed.unwrap_or_else(time_seed);
    if args.text {
        ht_text::run(data, seed, args.auto);
        return;
    }
    ht_gui::run(
        data,
        seed,
        ht_gui::GuiOptions {
            screenshot: args.screenshot,
            bot_steps: args.bot_steps,
            pick_card: args.pick_card,
            inspect_stop: args.inspect_stop,
            zoom: args.zoom,
            data_dir: args.data,
            show_run_chooser: args.show_run_chooser,
            allow_transit: args.transit,
            save_file: args.save_file,
            resume: args.resume,
            assets,
        },
    );
}
