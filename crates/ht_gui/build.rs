//! Bake all configured cities once; Cargo reruns this when terrain code or data changes.
use std::{collections::BTreeSet, env, fs, path::PathBuf};
fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let data_dir = env::var_os("HT_CITY_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("assets/data"));
    println!("cargo:rerun-if-env-changed=HT_CITY_DATA");
    println!("cargo:rerun-if-changed={}", data_dir.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("crates/ht_terrain/src").display()
    );
    let data = ht_core::GameData::load(&data_dir).expect("city build data must be valid");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut generated = BTreeSet::new();
    let mut index = String::from(
        "pub(crate) fn city_bytes(fingerprint:u64)->Option<&'static [u8]> { match fingerprint {\n",
    );
    for map in &data.maps {
        let fingerprint = ht_terrain::baked::map_fingerprint(map);
        if !generated.insert(fingerprint) {
            continue;
        }
        let path = out.join(format!("city-{fingerprint:016x}.bin"));
        fs::write(&path, ht_terrain::baked::bake_city(map)).expect("write baked city");
        index.push_str(&format!(
            "{fingerprint} => Some(include_bytes!({:?})),\n",
            path
        ));
    }
    index.push_str("_ => None, }}\n");
    fs::write(out.join("city_assets.rs"), index).expect("write baked city index");
}
