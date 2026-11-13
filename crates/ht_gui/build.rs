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
    let datasets: Vec<_> = ["easy", "normal", "hard"]
        .into_iter()
        .map(|difficulty| {
            ht_core::GameData::load_difficulty(&data_dir, difficulty)
                .expect("city build data must be valid")
        })
        .collect();
    let real_path = root.join("real_maps/luxembourg.json");
    println!("cargo:rerun-if-changed={}", real_path.display());
    let real = ht_terrain::real::RealCity::load(&real_path)
        .expect("prepare real_maps/luxembourg.json with tools/fetch_real_maps.py");
    let anchor_path = root.join("real_maps/game_anchors.json");
    println!("cargo:rerun-if-changed={}", anchor_path.display());
    let anchors = ht_terrain::anchors::AnchorRegistry::load(&anchor_path)
        .expect("valid reviewed game anchors");
    let mut anchor_index = String::from(
        "pub(crate) fn city_anchors(fingerprint:u64)-> &'static [(&'static str,[f32;2],&'static str,&'static str,ht_terrain::anchors::AnchorPlacement)] {match fingerprint {\n",
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut scale_index = String::from(
        "pub(crate) fn city_scale(fingerprint:u64)->Option<f32> {match fingerprint {\n",
    );
    let mut generated = BTreeSet::new();
    let mut index = String::from(
        "pub(crate) fn city_bytes(fingerprint:u64)->Option<&'static [u8]> { match fingerprint {\n",
    );
    for map in datasets.iter().flat_map(|data| &data.maps) {
        if map.city.as_deref() == Some("luxembourg") {
            let end = [
                real.origin[0] + (real.width - 1) as f32 * real.step,
                real.origin[1] + (real.height - 1) as f32 * real.step,
            ];
            assert!(
                map.nodes
                    .iter()
                    .all(|node| (0..2)
                        .all(|i| node.pos[i] >= real.origin[i] && node.pos[i] <= end[i])),
                "Game map exceeds the registered GIS extent; prepare real_maps/luxembourg.json for the new extent"
            );
        }
        let fingerprint = ht_terrain::baked::map_fingerprint(map);
        if !generated.insert(fingerprint) {
            continue;
        }
        if map.city.as_deref() == Some("luxembourg") {
            scale_index.push_str(&format!(
                "{fingerprint} => Some({:?}f32),\n",
                real.vertical_scale
            ));
            anchor_index.push_str(&format!("{fingerprint} => &[\n"));
            for anchor in anchors
                .resolve(map, &real)
                .expect("geographic anchors must match their reviewed sources")
            {
                anchor_index.push_str(&format!("({:?}, [{:?}f32,{:?}f32], {:?}, {:?}, ht_terrain::anchors::AnchorPlacement::{:?}),\n",
                    anchor.game_id,anchor.place.position[0],anchor.place.position[1],anchor.place.name,anchor.place.id,anchor.placement));
            }
            anchor_index.push_str("],\n");
        }
        let path = out.join(format!("city-{fingerprint:016x}.bin"));
        fs::write(
            &path,
            ht_terrain::baked::bake_city_with_positions(
                map,
                if map.city.as_deref() == Some("luxembourg") {
                    Some(&real)
                } else {
                    None
                },
                &if map.city.as_deref() == Some("luxembourg") {
                    anchors.resolve(map, &real)
                        .expect("valid geographic anchors")
                        .into_iter()
                        .map(|anchor| (anchor.game_id.to_owned(), anchor.place.position))
                        .collect()
                } else {
                    Default::default()
                },
            ),
        )
        .expect("write baked city");
        index.push_str(&format!(
            "{fingerprint} => Some(include_bytes!({:?})),\n",
            path
        ));
    }
    index.push_str("_ => None, }}\n");
    anchor_index.push_str("_=> &[],}}\n");
    index.push_str(&anchor_index);
    scale_index.push_str("_=>None,}}\n");
    index.push_str(&scale_index);
    fs::write(out.join("city_assets.rs"), index).expect("write baked city index");
}
