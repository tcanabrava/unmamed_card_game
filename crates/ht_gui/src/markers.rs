//! This game's signs, and marker sizing for the city camera.
use crate::prelude::*;
use std::collections::BTreeMap;
pub(crate) fn place_symbol(kind: &str, known: bool) -> &'static str {
    if !known {
        return "?";
    }
    match kind {
        "residence" | "cheap_residence" | "friend" | "abandoned" => "⌂",
        "university" => "U",
        "job" => "€",
        "restaurant" => "F",
        "bar" => "B",
        "hub" => "T",
        _ => "•",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_signs_never_disclose_purpose() {
        for kind in [
            "residence",
            "job",
            "university",
            "hub",
            "bar",
            "restaurant",
            "street",
        ] {
            assert_eq!(place_symbol(kind, false), "?");
        }
        assert_ne!(place_symbol("hub", true), place_symbol("residence", true));
    }
}

/// Size before hierarchy propagation so newly spawned meshes never render at unit scale.
pub(crate) fn size_markers(
    camera: Single<(&Camera, &Transform), With<CityCamera>>,
    cam: Res<CameraControl>,
    mut markers: Query<(&MapMarker, &mut Transform, &mut Visibility), Without<CityCamera>>,
) {
    let global = GlobalTransform::from(*camera.1);
    for (marker, mut tf, mut visibility) in &mut markers {
        if marker.role.marker_visible(cam.zoom)
            && let (Ok(point), Ok(unit)) = (
                camera.0.world_to_viewport(&global, tf.translation),
                camera
                    .0
                    .world_to_viewport(&global, tf.translation + Vec3::X),
            )
        {
            tf.scale = Vec3::splat(marker_size(marker.role) / point.distance(unit).max(0.001));
            *visibility = Visibility::Inherited;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}
#[derive(Resource, Default)]
pub(crate) struct MapEntityCache {
    pub key: Option<(usize, u64, usize)>,
    pub root: Option<Entity>,
    pub nodes: BTreeMap<String, (String, Entity)>,
}
