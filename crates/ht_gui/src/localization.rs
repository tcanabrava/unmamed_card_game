//! Fluent-backed text. Entities retain message IDs and typed arguments, not English templates.
use crate::prelude::*;
use bevy::asset::{LoadState, LoadedFolder};
use bevy_fluent::{BundleAsset, FluentPlugin, Locale, Localization, LocalizationBuilder};
use fluent::{FluentArgs, FluentValue};
use fluent_content::{Content, Request};

pub(crate) use ht_core::message::{Argument, Message as UiText, content, msg, signed, text_list};
pub(crate) trait ResolveText {
    fn resolve(&self, catalog: &Localization) -> String;
}
impl ResolveText for UiText {
    fn resolve(&self, catalog: &Localization) -> String {
        match self {
            Self::Raw(s) => s.clone(),
            Self::Message { id, args, fallback } => {
                let mut fluent = FluentArgs::new();
                for (key, value) in args {
                    fluent.set(
                        key.clone(),
                        match value {
                            Argument::Number(n) => FluentValue::from(*n),
                            Argument::Text(s) => FluentValue::from(s.resolve(catalog)),
                        },
                    );
                }
                catalog
                    .content(Request::new(id).args(&fluent))
                    .or_else(|| fallback.as_ref().map(|s| s.resolve(catalog)))
                    .unwrap_or_else(|| {
                        error!(message_id=%id,"Missing Fluent message");
                        format!("⟦{id}⟧")
                    })
            }
        }
    }
}
#[derive(Component, Clone)]
pub(crate) struct TranslatedText(pub UiText);
#[derive(Resource)]
struct LocaleFolder(Handle<LoadedFolder>);
pub(crate) struct GameLocalizationPlugin;
impl Plugin for GameLocalizationPlugin {
    fn build(&self, app: &mut App) {
        let requested = std::env::var("HOSTILE_TAKEOVER_LOCALE").unwrap_or_else(|_| "en-US".into());
        app.add_plugins(FluentPlugin)
            .insert_resource(
                Locale::new(
                    requested
                        .parse()
                        .unwrap_or_else(|_| "en-US".parse().unwrap()),
                )
                .with_default("en-US".parse().unwrap()),
            )
            .init_resource::<Localization>()
            .add_systems(Startup, load_locales)
            .add_systems(Update, refresh_catalog)
            .add_systems(
                PostUpdate,
                translate_text.before(bevy::ui::UiSystems::Layout),
            );
    }
}
fn load_locales(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(LocaleFolder(server.load_folder("locales")));
}
fn refresh_catalog(
    folder: Option<Res<LocaleFolder>>,
    server: Res<AssetServer>,
    builder: LocalizationBuilder,
    locale: Res<Locale>,
    bundles: Res<Assets<BundleAsset>>,
    mut catalog: ResMut<Localization>,
) {
    let Some(folder) = folder else {
        return;
    };
    if matches!(server.get_load_state(&folder.0), Some(LoadState::Loaded))
        && (catalog.is_empty() || locale.is_changed() || bundles.is_changed())
    {
        *catalog = builder.build(&folder.0);
    }
}
/// Fills every translated `Text`. Until the catalog is loaded (or if it never
/// loads) the embedded English is shown, so the UI is never blank.
pub(crate) fn translate_text(
    catalog: Res<Localization>,
    mut texts: Query<(Ref<TranslatedText>, &mut Text)>,
) {
    for (source, mut text) in &mut texts {
        if !catalog.is_changed() && !source.is_changed() {
            continue;
        }
        let value = if catalog.is_empty() {
            source.0.english()
        } else {
            // bevy_fluent keeps Fluent's bidi isolation marks around arguments;
            // the UI font has no glyphs for them.
            source
                .0
                .resolve(&catalog)
                .replace(['\u{2068}', '\u{2069}'], "")
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

pub(crate) fn place_name(game: &Game, id: &str) -> UiText {
    content("place", id, "name", game.node_name(id))
}

pub(crate) fn country_text(n: ht_core::game::Nationality, field: &str) -> UiText {
    let p = n.profile();
    let raw = match field {
        "country" => &p.country,
        "nationality" => &p.nationality,
        _ => &p.description,
    };
    content("country", &p.country.to_lowercase(), field, raw)
}
pub(crate) fn objective_text(game: &Game) -> UiText {
    game.objective_message()
}
pub(crate) fn node_option_text(game: &Game, option: &ht_core::game::NodeOption) -> UiText {
    use ht_core::game::NodeOptionKind;
    match option.kind {
        NodeOptionKind::Action(index) => {
            let kind = &game.map().node(&game.position).unwrap().kind;
            let action = &game.data.node_types[kind].actions[index];
            let label = content("action", &format!("{kind}-{index}"), "label", &action.label);
            if action.cost > 0 {
                msg("action-cost")
                    .arg("action", label)
                    .arg("cost", game.scaled_cost(action.cost))
            } else {
                label
            }
        }
        NodeOptionKind::Store => store_text(game, &game.position).unwrap_or_default(),
        NodeOptionKind::Rest => msg("action-rest"),
        NodeOptionKind::Hospital => hospital_text(game, &game.position).unwrap_or_default(),
        NodeOptionKind::Garment(index) => garment_text(game, index),
        NodeOptionKind::CallHome => game.call_home_label(),
        NodeOptionKind::Leave => msg("ui-end-turn"),
        NodeOptionKind::Exit if game.objective_met() => game.exit_label(),
        NodeOptionKind::Exit => msg("action-exit-locked").arg("objective", objective_text(game)),
    }
}

/// A garment on sale where the student stands, with today's price.
fn garment_text(game: &Game, index: usize) -> UiText {
    game.garments_at(&game.position)
        .into_iter()
        .find(|(i, _)| *i == index)
        .map(|(i, price)| game.garment_label(i, price))
        .unwrap_or_default()
}

/// The store at a place, with today's price.
pub(crate) fn store_text(game: &Game, place: &str) -> Option<UiText> {
    use ht_core::data::StoreKind;
    let kind = game.store_at(place)?;
    let label = match kind {
        StoreKind::Bookshop => "action-bookshop",
        StoreKind::Recycling => "action-recycling",
    };
    Some(msg(label).arg("cost", game.store_price_from(place)))
}

/// The hospital at a place, with today's price.
pub(crate) fn hospital_text(game: &Game, place: &str) -> Option<UiText> {
    let price = game.hospital_price(place)?;
    Some(msg("action-hospital").arg("cost", price))
}

pub(crate) fn journey_text(game: &Game, to: &str) -> UiText {
    game.journey_message(to)
}

/// Old saves retain authored memory text. Recover its stable content identity without changing exam ordering or RNG.
pub(crate) fn memory_text(game: &Game, raw: &str) -> UiText {
    let cfg = &game.data.config.final_exam;
    let starting = game.nationality.map_or(game.data.config.start_money, |n| {
        n.profile().starting_money(game.data.config.start_money)
    });
    let memories = std::iter::once(("arrival".to_string(), &cfg.arrival))
        .chain(std::iter::once(("eviction".to_string(), &cfg.eviction)))
        .chain(
            game.data
                .enemies
                .iter()
                .filter_map(|(id, e)| e.memory.as_ref().map(|m| (id.clone(), m))),
        );
    for (id, memory) in memories {
        for (field, text) in [("question", &memory.question), ("answer", &memory.answer)] {
            if text.replace("{starting_money}", &starting.to_string()) == raw {
                return msg(format!("memory-{}-{field}", id.replace('_', "-")))
                    .arg("starting-money", starting)
                    .fallback(raw);
            }
        }
    }
    if let Some(i) = cfg.decoys.iter().position(|s| s == raw) {
        return msg(format!("memory-decoy-{i}")).fallback(raw);
    }
    raw.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_ending_cause_has_a_title() {
        for cause in ht_core::data::EndingCause::ALL {
            let id = format!("ending-{}", format!("{cause:?}").to_lowercase());
            assert!(!msg(&id).english().starts_with('⟦'), "{id}");
        }
    }
}
