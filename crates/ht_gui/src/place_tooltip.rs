//! What a stop on the map offers, beside the pointer: who waits there, what
//! you can do and what the walk costs. Unexplored stops only say so.
use crate::prelude::*;

/// `--hover-stop ID`: pretend the pointer is on this stop.
#[derive(Resource)]
pub(crate) struct DevHover(pub String);

const WIDTH: f32 = 272.;
/// More actions than this are left for the arrival menu.
const MAX_ACTIONS: usize = 4;

#[derive(Clone, PartialEq)]
pub(crate) struct PlaceCard {
    badge: &'static str,
    title: UiText,
    kind: Option<UiText>,
    /// Who or what is there, in its own colour.
    present: Vec<(UiText, Color)>,
    offers: Vec<UiText>,
    walk: UiText,
    reachable: bool,
    note: Option<UiText>,
}

pub(crate) fn describe_place(
    state: &UiState,
    exploration: &Exploration,
    terrain: &TerrainCache,
    id: &str,
) -> Option<PlaceCard> {
    let g = &state.game;
    let node = g.map().node(id)?;
    let p = map_point(node, terrain);
    let here = g.position == id;
    let home = g.student.home.as_deref() == Some(id);
    let goal = g.map().exit == id;
    let walk = if here { msg("ui-current-place") } else { crate::radial_menu::travel_words(g, id).1 };
    let reachable = !here
        && matches!(g.phase, Phase::Move { .. })
        && g.destinations().iter().any(|(stop, _)| stop == id);
    let token = |other| if goal { "goal" } else if home { "home" } else { other };
    if !exploration.known(p) && !here {
        return Some(PlaceCard {
            badge: token("unknown"),
            title: msg(if goal {
                "map-goal-unknown"
            } else if home {
                "map-home-unknown"
            } else {
                "map-tooltip-unexplored"
            }),
            kind: (!goal && !home).then(|| msg("map-tooltip-explore")),
            present: vec![],
            offers: vec![],
            walk,
            reachable,
            note: None,
        });
    }
    let kind = state.data.node_types.get(&node.kind);
    let seen = in_sight(exploration, terrain, p) || here;
    let present = node_tags(state, &palette(&g.season().id), id)
        .into_iter()
        .filter(|(_, _, role)| seen || matches!(role, MapRole::Home | MapRole::Goal))
        .map(|(text, color, _)| (text, color))
        .collect();
    let closed = seen && g.laws.get(id).is_some_and(|law| state.data.laws[&law.law].blocks);
    let mut offers: Vec<UiText> = kind
        .into_iter()
        .filter(|_| !closed)
        .flat_map(|kind| kind.actions_on(g.round))
        .take(MAX_ACTIONS)
        .map(|(i, action)| {
            let label = content("action", &format!("{}-{i}", node.kind), "label", &action.label);
            let cost = g.scaled_cost(action.cost);
            if cost > 0 {
                msg("action-cost").arg("action", label).arg("cost", cost)
            } else {
                label
            }
        })
        .collect();
    offers.extend(crate::localization::hospital_text(g, id));
    if !closed {
        offers.extend(g.garments_at(id).into_iter().map(|(i, price)| g.garment_label(i, price)));
    }
    // The stock is worth a detour, so a known store shows it from any distance.
    if !closed && let Some(store) = crate::localization::store_text(g, id) {
        offers.push(store);
        offers.extend(g.store_stock(id).iter().map(|card| {
            msg("store-tooltip-card")
                .arg("name", content("card", card, "name", &g.data.cards[card].name))
                .arg("cost", g.store_price(ht_core::data::StoreKind::Bookshop, card))
        }));
    }
    Some(PlaceCard {
        badge: token(crate::pawns::badge(&node.kind).unwrap_or("street")),
        title: place_name(g, id),
        kind: Some(content(
            "node-type",
            &node.kind,
            "name",
            kind.map_or(node.kind.as_str(), |kind| kind.name.as_str()),
        )),
        present,
        offers,
        walk,
        reachable,
        note: Some(real_world_note(terrain, id)),
    })
}

fn draw(tip: &mut ChildSpawnerCommands, fonts: &Fonts, assets: &AssetServer, card: &PlaceCard) {
    let column = |gap| Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(gap),
        min_width: Val::Px(0.),
        flex_shrink: 1.,
        ..default()
    };
    tip.spawn((
        Node { column_gap: Val::Px(10.), align_items: AlignItems::Center, ..default() },
        Pickable::IGNORE,
    ))
    .with_children(|head| {
        head.spawn((
            ImageNode::new(assets.load(format!("ui/places/{}.png", card.badge))),
            Node { width: Val::Px(40.), height: Val::Px(40.), flex_shrink: 0., ..default() },
            Pickable::IGNORE,
        ));
        head.spawn((column(2.), Pickable::IGNORE)).with_children(|words| {
            words.spawn(bold(fonts, card.title.clone(), 16., INK));
            if let Some(kind) = &card.kind {
                words.spawn(text(fonts, kind.clone(), 12., PENCIL));
            }
        });
    });
    for (who, color) in &card.present {
        tip.spawn((
            Node { align_self: AlignSelf::FlexStart, padding: UiRect::axes(px(8.), px(3.)), ..default() },
            BackgroundColor(*color),
            Pickable::IGNORE,
        ))
        .with_child(bold(fonts, who.clone(), 13., INK));
    }
    if !card.offers.is_empty() {
        tip.spawn((column(4.), Pickable::IGNORE)).with_children(|list| {
            for offer in &card.offers {
                list.spawn((
                    Node { column_gap: Val::Px(7.), ..default() },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn(bold(fonts, UiText::Raw("›".into()), 13., TAB));
                    row.spawn((column(0.), Pickable::IGNORE))
                        .with_child(text(fonts, offer.clone(), 13., INK));
                });
            }
        });
    }
    tip.spawn((
        Node { height: Val::Px(1.), width: Val::Percent(100.), ..default() },
        BackgroundColor(INK.with_alpha(0.25)),
        Pickable::IGNORE,
    ));
    tip.spawn(bold(fonts, card.walk.clone(), 13., if card.reachable { TAB } else { PENCIL }));
    if let Some(note) = &card.note {
        tip.spawn(text(fonts, note.clone(), 11., PENCIL));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn update_tooltip(
    mut commands: Commands,
    state: Res<UiState>,
    scene: Res<MapScene>,
    chooser: Option<Res<RunChooser>>,
    presentation: Option<Res<Presentation>>,
    browser: Option<Res<PileBrowser>>,
    (terrain, exploration, fonts, assets): (
        Res<TerrainCache>,
        Res<Exploration>,
        Option<Res<Fonts>>,
        Res<AssetServer>,
    ),
    cam: Res<CameraControl>,
    (hover, dev, pointer): (Res<HoverMap>, Option<Res<DevHover>>, Res<MapPointer>),
    ui_nodes: Query<(), With<Node>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<CityCamera>>,
    mut tip: Single<(Entity, &mut Node, &mut Visibility, &ComputedNode), With<Tooltip>>,
    mut previous: Local<Option<(u64, String, PlaceCard)>>,
) {
    let (entity, node, visibility, computed) = &mut *tip;
    // The rules may already be back on the map while a fight still plays out.
    let blocked = !pointer.enabled
        || !matches!(state.game.phase, Phase::Bus | Phase::Move { .. } | Phase::Node)
        || story_active(&state.game)
        || chooser.as_ref().is_some_and(|chooser| chooser.open)
        || presentation.as_ref().is_some_and(|presentation| presentation.busy())
        || browser.as_ref().is_some_and(|browser| browser.open.is_some());
    let (camera, tf) = *camera;
    let target = if blocked {
        None
    } else if let Some(dev) = &dev {
        scene.places.iter().find(|place| place.id == dev.0).and_then(|place| {
            Some((camera.world_to_viewport(tf, place.position).ok()?, place.id.as_str()))
        })
    } else {
        (!pointer_over_ui(&hover, &ui_nodes))
            .then(|| window.cursor_position())
            .flatten()
            .and_then(|p| Some((p, crate::pawns::pick_place(&scene, &state, p, cam.zoom, camera, tf)?)))
    };
    // The chosen stop has its own label; a second one would cover the route.
    let target = target.filter(|(_, id)| dev.is_some() || state.inspected.as_deref() != Some(*id));
    let (Some((pointer, id)), Some(fonts)) = (target, fonts) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    if previous.as_ref().is_none_or(|(revision, shown, _)| *revision != scene.revision || shown != id) {
        let Some(card) = describe_place(&state, &exploration, &terrain, id) else {
            visibility.set_if_neq(Visibility::Hidden);
            return;
        };
        if previous.as_ref().is_none_or(|(_, _, old)| *old != card) {
            commands
                .entity(*entity)
                .despawn_related::<Children>()
                .with_children(|tip| draw(tip, &fonts, &assets, &card));
        }
        *previous = Some((scene.revision, id.to_owned(), card));
    }
    let height = (computed.size().y * computed.inverse_scale_factor()).max(120.);
    let width = WIDTH.min((window.width() - 16.).max(1.));
    let left = Val::Px((pointer.x + 16.).min((window.width() - width - 8.).max(8.)));
    let top = Val::Px((pointer.y + 14.).min((window.height() - height - 8.).max(TOP)));
    if (node.width, node.left, node.top) != (Val::Px(width), left, top) {
        (node.width, node.left, node.top) = (Val::Px(width), left, top);
    }
    visibility.set_if_neq(Visibility::Inherited);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn words(card: &PlaceCard) -> String {
        let present = card.present.iter().map(|(text, _)| text);
        std::iter::once(&card.title)
            .chain(&card.kind)
            .chain(present)
            .chain(&card.offers)
            .chain([&card.walk])
            .chain(&card.note)
            .map(|text| text.english())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_stop_under_fog_reveals_neither_its_name_nor_who_waits_there() {
        let (mut state, exploration, terrain) = crate::places::tests::setup();
        let g = &state.game;
        let far = g.map().nodes.iter()
            .find(|n| n.kind != "street" && n.id != g.map().exit && !exploration.known(map_point(n, &terrain)))
            .unwrap()
            .clone();
        state.game.node_enemies.insert(far.id.clone(), "landlord".into());
        let card = describe_place(&state, &exploration, &terrain, &far.id).unwrap();
        assert_eq!(card.badge, "unknown");
        assert!(card.present.is_empty() && card.offers.is_empty() && card.note.is_none());
        let shown = words(&card);
        assert!(!shown.contains(&far.name) && !shown.contains("Landlord"), "{shown}");
    }

    #[test]
    fn a_remembered_stop_keeps_its_offers_but_not_its_visitors() {
        let (mut state, mut exploration, terrain) = crate::places::tests::setup();
        let bounds = exploration.bounds().unwrap();
        let seed = state.game.seed;
        let here = exploration.player.unwrap();
        let far = state.game.map().nodes.iter()
            .find(|n| n.kind == "university" && map_point(n, &terrain).distance(here) > SIGHT * 2.)
            .unwrap()
            .clone();
        let there = map_point(&far, &terrain);
        state.game.node_enemies.insert(far.id.clone(), "landlord".into());
        exploration.reveal(seed, "city".into(), bounds, there);
        let near = describe_place(&state, &exploration, &terrain, &far.id).unwrap();
        assert!(near.present.iter().any(|(who, _)| who.contains("Landlord")));
        exploration.reveal(seed, "city".into(), bounds, here);
        let remembered = describe_place(&state, &exploration, &terrain, &far.id).unwrap();
        assert!(!words(&remembered).contains("Landlord"));
        assert!(!remembered.offers.is_empty());
    }

    #[test]
    fn a_known_bookshop_lists_its_stock() {
        let (mut state, exploration, terrain) = crate::places::tests::setup();
        let shop = state.data.stores.as_ref().unwrap().bookshops[0].clone();
        state.game.position = shop.clone();
        let shown = words(&describe_place(&state, &exploration, &terrain, &shop).unwrap());
        assert!(shown.contains("Buy cards (from €"), "{shown}");
        for card in state.game.store_stock(&shop) {
            assert!(shown.contains(&state.data.cards[&card].name), "{shown}");
        }
    }
}
