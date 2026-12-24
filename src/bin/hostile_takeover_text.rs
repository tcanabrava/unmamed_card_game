//! Hostile Takeover in the terminal (no Bevy).

use ht_core::assets::{find_assets, time_seed};
use ht_core::cli::Args;
use std::path::Path;

fn main() {
    let args = Args::parse();
    let assets = find_assets(Path::new(env!("CARGO_MANIFEST_DIR")));
    let data = args.load_data(&assets);
    ht_text::run(
        data,
        args.seed.unwrap_or_else(time_seed),
        args.auto,
        args.deck_style,
    );
}
