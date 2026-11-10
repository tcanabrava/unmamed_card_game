//! Finding the `assets/` folder and picking a seed.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The `assets/` folder: in the working directory (when run from the
/// project), next to the executable (when shipped), or `fallback/assets`
/// (front-ends pass their `CARGO_MANIFEST_DIR`).
pub fn find_assets(fallback: &Path) -> PathBuf {
    let mut candidates = vec![PathBuf::from("assets")];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("assets"));
    }
    candidates.push(fallback.join("assets"));
    let found = candidates.iter().find(|c| c.join("data").is_dir()).cloned().unwrap_or_else(|| candidates[0].clone());
    std::fs::canonicalize(&found).unwrap_or(found)
}

/// A seed from the clock, for "just play" runs.
pub fn time_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}
