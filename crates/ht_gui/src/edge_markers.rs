//! When you, or the exit of a finished chapter, are off screen, a token at the edge points the
//! way. Clicking it moves the camera there.
use crate::prelude::*;

#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum EdgeMarker {
    Player,
    Goal,
}
#[derive(Component)]
pub(crate) struct EdgeArrow;

const SIZE: f32 = 54.;

pub(crate) fn spawn_edge_markers(mut commands: Commands, assets: Res<AssetServer>) {
    for (marker, picture) in [
        (EdgeMarker::Player, "ui/pawns/student.png"),
        (EdgeMarker::Goal, "ui/places/goal.png"),
    ] {
        commands
            .spawn((
                marker,
                MapUiBlocker,
                GlobalZIndex(4),
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(SIZE),
                    height: px(SIZE),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(3.)),
                    border_radius: BorderRadius::all(percent(50.)),
                    ..default()
                },
                BackgroundColor(CARD_FACE),
                BorderColor::all(INK),
                Hoverable { base: CARD_FACE, hover: PAPER_HOVER },
                UiAction::FindPlayer,
            ))
            .with_children(|token| {
                token.spawn((
                    EdgeArrow,
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(14.),
                        height: px(14.),
                        ..default()
                    },
                    UiTransform::IDENTITY,
                    BackgroundColor(INK),
                    Pickable::IGNORE,
                    ZIndex(-1),
                ));
                let mut face = token.spawn((
                    ImageNode::new(assets.load(picture)),
                    Node { width: px(42.), height: px(42.), ..default() },
                    Pickable::IGNORE,
                ));
                if marker == EdgeMarker::Player {
                    face.insert(StudentPiece);
                }
            });
    }
}

/// Where the ray from the middle of `area` towards `target` leaves it, or
/// `None` while the target is inside.
fn edge_point(area: Rect, target: Vec2) -> Option<Vec2> {
    if area.contains(target) {
        return None;
    }
    let (center, half) = (area.center(), area.half_size());
    let d = target - center;
    let t = (half.x / d.x.abs().max(0.001)).min(half.y / d.y.abs().max(0.001));
    Some(center + d * t)
}

#[allow(clippy::type_complexity)]
pub(crate) fn update_edge_markers(
    state: Res<UiState>,
    terrain: Res<TerrainCache>,
    exploration: Res<Exploration>,
    motion: Res<TravelMotion>,
    chooser: Option<Res<RunChooser>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
    mut markers: Query<(&EdgeMarker, &mut Node, &mut Visibility, &mut UiAction, &Children), Without<EdgeArrow>>,
    mut arrows: Query<(&mut Node, &mut UiTransform), With<EdgeArrow>>,
) {
    let game = &state.game;
    let on_map = matches!(game.phase, Phase::Bus | Phase::Move { .. } | Phase::Node)
        && !motion.busy()
        && !story_active(game)
        && !chooser.is_some_and(|c| c.open);
    let margin = SIZE * 0.5 + 14.;
    let area = Rect::new(
        margin,
        TOP + margin,
        window.width() - margin,
        window.height() - CARD_PEEK - margin,
    );
    let (camera, tf) = *camera;
    for (marker, mut node, mut visibility, mut action, children) in &mut markers {
        let point = match marker {
            EdgeMarker::Player => exploration.player,
            EdgeMarker::Goal if !game.objective_met() => None,
            EdgeMarker::Goal => game.map().node(&game.map().exit).map(|n| map_point(n, &terrain)),
        };
        let edge = point.filter(|_| on_map).and_then(|p| {
            let world = p.extend(terrain.navigation_height.max(MAP_HEIGHT));
            // North is up, so the ground direction serves behind the camera.
            let screen = camera.world_to_viewport(tf, world).unwrap_or_else(|_| {
                let d = p - tf.translation().truncate();
                area.center() + Vec2::new(d.x, -d.y).normalize_or_zero() * 1e5
            });
            // Fully visible pieces near the edge need no token.
            edge_point(area.inflate(margin * 0.7), screen)?;
            edge_point(area, screen)
        });
        let Some(at) = edge else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let wanted = match marker {
            EdgeMarker::Player => UiAction::FindPlayer,
            EdgeMarker::Goal => UiAction::Locate(game.map().exit.clone()),
        };
        *action = wanted;
        let (left, top) = (px(at.x - SIZE * 0.5), px(at.y - SIZE * 0.5));
        if (node.left, node.top) != (left, top) {
            (node.left, node.top) = (left, top);
        }
        let way = (at - area.center()).normalize_or_zero();
        for child in children.iter() {
            if let Ok((mut arrow, mut turn)) = arrows.get_mut(child) {
                // Children are placed inside the 3 px border.
                let tip = Vec2::splat(SIZE * 0.5 - 3. - 7.) + way * (SIZE * 0.5 + 1.);
                if (arrow.left, arrow.top) != (px(tip.x), px(tip.y)) {
                    (arrow.left, arrow.top) = (px(tip.x), px(tip.y));
                    turn.rotation = Rot2::radians(way.to_angle() + std::f32::consts::FRAC_PI_4);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tokens_sit_on_the_border_towards_their_target() {
        let area = Rect::new(0., 0., 200., 100.);
        assert_eq!(edge_point(area, Vec2::new(50., 50.)), None);
        assert_eq!(edge_point(area, Vec2::new(900., 50.)), Some(Vec2::new(200., 50.)));
        let corner = edge_point(area, Vec2::new(-900., -950.)).unwrap();
        assert!(corner.y.abs() < 0.01 && (0. ..=200.).contains(&corner.x));
    }
}
