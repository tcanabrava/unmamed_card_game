//! Bake all configured cities once; Cargo reruns this when terrain code or data changes.
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::PathBuf,
};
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
    println!("cargo:rerun-if-env-changed=HT_REAL_CITY_DIR");
    let real_dir = env::var_os("HT_REAL_CITY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("real_maps"));
    let anchor_path = root.join("real_maps/game_anchors.json");
    println!("cargo:rerun-if-changed={}", anchor_path.display());
    let anchors = ht_terrain::anchors::AnchorRegistry::load(&anchor_path)
        .expect("valid reviewed game anchors");
    let mut real_cities = BTreeMap::new();
    for id in datasets
        .iter()
        .flat_map(|data| &data.maps)
        .filter_map(|map| map.city.as_deref())
    {
        if real_cities.contains_key(id) {
            continue;
        }
        let path = if id == "luxembourg" {
            root.join("real_maps/luxembourg.json")
        } else {
            assert!(
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)),
                "Invalid geographic city id {id}"
            );
            real_dir.join(id).join("terrain.json")
        };
        println!("cargo:rerun-if-changed={}", path.display());
        let real = if id == "luxembourg" || path.exists() {
            Some(
                ht_terrain::real::RealCity::load(&path)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display())),
            )
        } else {
            None
        };
        let credit = if id == "luxembourg" {
            Some("ACT Luxembourg (CC0)".to_string())
        } else if real.is_some() {
            let manifest = path.with_file_name("sources.json");
            println!("cargo:rerun-if-changed={}", manifest.display());
            fs::read(manifest)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                .and_then(|value| value["elevation_credit"].as_str().map(str::to_owned))
        } else {
            None
        };
        real_cities.insert(id, (real, credit));
    }
    let mut anchor_index = String::from(
        "pub(crate) fn city_anchors(fingerprint:u64)-> &'static [(&'static str,[f32;2],&'static str,&'static str,ht_terrain::anchors::AnchorPlacement)] {match fingerprint {\n",
    );
    let mut elevations = String::from("pub(crate) fn city_ground(key: u64, id: &str) -> f32 { match (key, id) {\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut scale_index = String::from(
        "pub(crate) fn city_scale(fingerprint:u64)->Option<f32> {match fingerprint {\n",
    );
    let mut credit_index = String::from(
        "pub(crate) fn city_elevation_credit(fingerprint:u64)->Option<&'static str> { match fingerprint {\n",
    );
    let mut generated = BTreeSet::new();
    let mut index = String::from(
        "pub(crate) fn city_bytes(fingerprint:u64)->Option<&'static [u8]> { match fingerprint {\n",
    );
    for map in datasets.iter().flat_map(|data| &data.maps) {
        let registration = map.city.as_deref().and_then(|id| real_cities.get(id));
        let real = registration.and_then(|(real, _)| real.as_ref());
        if let Some(real) = real {
            let end = [
                real.origin[0] + (real.width - 1) as f32 * real.step,
                real.origin[1] + (real.height - 1) as f32 * real.step,
            ];
            assert!(
                map.nodes
                    .iter()
                    .all(|node| (0..2)
                        .all(|i| node.pos[i] >= real.origin[i] && node.pos[i] <= end[i])),
                "Game map {} exceeds the registered GIS extent",
                map.id,
            );
        }
        let fingerprint = ht_terrain::baked::map_fingerprint(map);
        if !generated.insert(fingerprint) {
            continue;
        }
        if let Some(real) = real {
            scale_index.push_str(&format!(
                "{fingerprint} => Some({:?}f32),\n",
                real.vertical_scale
            ));
        }
        if let Some(credit) = registration.and_then(|(_, credit)| credit.as_deref()) {
            credit_index.push_str(&format!("{fingerprint} => Some({credit:?}),\n"));
        }
        let mut positions = BTreeMap::new();
        if let Some(real) = real.filter(|_| map.city.as_deref() == Some("luxembourg")) {
            anchor_index.push_str(&format!("{fingerprint} => &[\n"));
            for anchor in anchors
                .resolve(map, real)
                .expect("geographic anchors must match their reviewed sources")
            {
                anchor_index.push_str(&format!("({:?}, [{:?}f32,{:?}f32], {:?}, {:?}, ht_terrain::anchors::AnchorPlacement::{:?}),\n",
                    anchor.game_id,anchor.place.position[0],anchor.place.position[1],anchor.place.name,anchor.place.id,anchor.placement));
                positions.insert(anchor.game_id.to_owned(), anchor.place.position);
            }
            anchor_index.push_str("],\n");
        }
        if let Some(real) = real {
            for node in map.nodes.iter().filter(|node| node.building.is_none()) {
                let position = positions.get(&node.id).copied().unwrap_or(node.pos);
                elevations.push_str(&format!("({fingerprint}, {:?}) => {:?}f32,\n", node.id, real.elevation(position)));
            }
        }
        let path = out.join(format!("city-{fingerprint:016x}.bin"));
        fs::write(
            &path,
            ht_terrain::baked::bake_city_with_positions(map, real, &positions),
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
    elevations.push_str("_ => 0., }}\n");
    index.push_str(&elevations);
    scale_index.push_str("_=>None,}}\n");
    index.push_str(&scale_index);
    credit_index.push_str("_=>None,}}\n");
    index.push_str(&credit_index);
    fs::write(out.join("city_assets.rs"), index).expect("write baked city index");
}
