//! Bookshops and recycling points: browse the fan, then confirm the deal.
use crate::card_gallery::{self as gallery, Gallery, Group};
use crate::prelude::*;
use ht_core::data::StoreKind;

#[derive(Resource, Default)]
pub(crate) struct Focus(pub usize);

#[derive(Component, Clone, Copy)]
pub(crate) enum StoreAction {
    Inspect(usize),
    Deal,
    Leave,
}

/// What lies on the counter: the stock, or the student's own cards.
fn counter(game: &Game) -> Option<(StoreKind, Vec<String>)> {
    if !matches!(game.phase, Phase::Store) {
        return None;
    }
    let kind = game.store_at(&game.position)?;
    let cards = match kind {
        StoreKind::Bookshop => game.store_stock(&game.position),
        StoreKind::Recycling => game.owned_cards(),
    };
    Some((kind, cards))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn input(
    mut state: ResMut<UiState>,
    mut focus: ResMut<Focus>,
    keys: Res<ButtonInput<KeyCode>>,
    mut presses: MessageReader<PointerPress>,
    actions: Query<&StoreAction>,
    parents: Query<&ChildOf>,
    mut chooser: ResMut<RunChooser>,
    browser: Res<PileBrowser>,
    presentation: Res<Presentation>,
    travel: Res<TravelMotion>,
) {
    let Some((kind, cards)) = counter(&state.game) else {
        focus.0 = 0;
        presses.clear();
        return;
    };
    if chooser.open || browser.open.is_some() || presentation.busy() || travel.busy() {
        presses.clear();
        return;
    }
    let last = cards.len().saturating_sub(1);
    focus.0 = focus.0.min(last);
    let click = presses
        .read()
        .filter(|e| e.button == PointerButton::Primary)
        .find_map(|e| {
            let entity = find_up(e.entity, &actions, &parents)?;
            actions.get(entity).ok().copied()
        });
    presses.clear();
    let action = click
        .or_else(|| {
            gallery::navigation(&keys, focus.0, cards.len()).map(StoreAction::Inspect)
        })
        .or_else(|| keys.just_pressed(KeyCode::Enter).then_some(StoreAction::Deal))
        .or_else(|| keys.just_pressed(KeyCode::Escape).then_some(StoreAction::Leave));
    match action {
        Some(StoreAction::Inspect(index)) => focus.0 = index.min(last),
        Some(StoreAction::Deal) => {
            if let Some(card) = cards.get(focus.0)
                && state.game.store_refusal(card).is_none()
            {
                state.dispatch(match kind {
                    StoreKind::Bookshop => UiAction::StoreBuy(focus.0),
                    StoreKind::Recycling => UiAction::StoreRemove(card.clone()),
                });
            }
        }
        Some(StoreAction::Leave) => {
            state.dispatch(UiAction::StoreLeave);
        }
        None => return,
    }
    // The same key must not also act on the map.
    chooser.consume_keys = true;
}

pub(crate) fn show(
    root: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    state: &UiState,
    size: Vec2,
    selected: usize,
) {
    let game = &state.game;
    let Some((kind, cards)) = counter(game) else {
        return;
    };
    let focused = cards.get(selected.min(cards.len().saturating_sub(1)));
    let price = focused.map_or(0, |card| game.store_price(kind, card));
    let refusal = focused.and_then(|card| game.store_refusal(card));
    let (title, hint, deal) = match kind {
        StoreKind::Bookshop => ("store-bookshop", "store-bookshop-hint", "store-buy"),
        StoreKind::Recycling => ("store-recycling", "store-recycling-hint", "store-remove"),
    };
    let gallery = Gallery {
        group: Group::Store,
        count: cards.len(),
        selected,
        accent: GOLD,
    };
    root.spawn((MapUiBlocker, gallery::backdrop()))
        .with_children(|panel| {
            gallery.show(
                panel,
                fonts,
                size,
                |header| {
                    header.spawn(bold(fonts, msg(title), 26., GOLD));
                    let line = if cards.is_empty() {
                        msg("store-sold-out").arg("rounds", game.restock_in())
                    } else {
                        msg(hint).arg("rounds", game.restock_in())
                    };
                    header.spawn(text(fonts, line, 15., TEXT));
                    header.spawn(bold(
                        fonts,
                        msg("store-purse")
                            .arg("money", game.student.money)
                            .arg("deals", game.deals_left())
                            .arg("cards", game.owned_cards().len()),
                        15.,
                        gallery::MINT,
                    ));
                },
                StoreAction::Inspect,
                |face, i| {
                    card_face(face, fonts, state, &cards[i]);
                    if kind == StoreKind::Bookshop {
                        let price = format!("€{}", game.store_price(kind, &cards[i]));
                        face.spawn((
                            Node {
                                width: percent(100.),
                                justify_content: JustifyContent::Center,
                                flex_shrink: 0.,
                                padding: UiRect::vertical(px(4.)),
                                ..default()
                            },
                            BackgroundColor(INK),
                        ))
                        .with_child(bold(fonts, price, 16., CARD_FACE));
                    }
                },
                |buttons| {
                    let open = refusal.is_none() && !cards.is_empty();
                    let label = match &refusal {
                        Some(reason) => reason.clone(),
                        None => msg(deal).arg("cost", price),
                    };
                    gallery::control(
                        buttons,
                        fonts,
                        label,
                        open.then_some(StoreAction::Deal),
                        open.then_some(GOLD),
                    );
                    gallery::control(
                        buttons,
                        fonts,
                        msg("store-leave"),
                        Some(StoreAction::Leave),
                        None,
                    );
                },
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsing_is_free_enter_buys_and_escape_returns_to_the_place() {
        let dir =
            std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let mut game = Game::new(Arc::new(GameData::load(&dir).unwrap()), 1867);
        game.position = game.data.stores.as_ref().unwrap().bookshops[0].clone();
        game.phase = Phase::Store;
        let stock = game.store_stock(&game.position);
        let (money, owned) = (game.student.money, game.owned_cards().len());
        let price = game.store_price(StoreKind::Bookshop, &stock[2]);
        let state = crate::playtest::state_for(game);
        let mut app = App::new();
        app.insert_resource(RunChooser::new(&state, dir))
            .insert_resource(state)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Focus>()
            .init_resource::<PileBrowser>()
            .init_resource::<Presentation>()
            .init_resource::<TravelMotion>()
            .add_message::<PointerPress>()
            .add_systems(Update, input);
        let press = |app: &mut App, key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
        };
        press(&mut app, KeyCode::End);
        assert_eq!(app.world().resource::<Focus>().0, 2);
        assert_eq!(app.world().resource::<UiState>().game.student.money, money);
        press(&mut app, KeyCode::Enter);
        let game = &app.world().resource::<UiState>().game;
        assert_eq!(game.student.money, money - price);
        assert_eq!(game.owned_cards().len(), owned + 1);
        assert!(game.owned_cards().contains(&stock[2]));
        press(&mut app, KeyCode::ArrowLeft);
        assert!(app.world().resource::<Focus>().0 < 2);
        press(&mut app, KeyCode::Escape);
        let game = &app.world().resource::<UiState>().game;
        assert!(matches!(game.phase, Phase::Node));
    }
}
