//! Exercise the actual bevy_fluent loaders and retained Text entities, without a renderer.
use crate::prelude::*;
use bevy::asset::AssetPlugin;
use bevy_fluent::{Locale, Localization};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

struct CatalogFixture(PathBuf);
impl CatalogFixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("ht_locale_assets_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let english = path.join("locales/en-US");
        let french = path.join("locales/fr");
        std::fs::create_dir_all(&english).unwrap();
        std::fs::create_dir_all(&french).unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/locales/en-US");
        for file in ["main.ftl.ron", "ui.ftl", "core.ftl", "dialogue.ftl"] {
            std::fs::copy(source.join(file), english.join(file)).unwrap();
        }
        std::fs::write(
            french.join("main.ftl.ron"),
            r#"(locale: "fr", resources: ["ui.ftl"])"#,
        )
        .unwrap();
        std::fs::write(
            french.join("ui.ftl"),
            r#"
ui-new-game = Nouvelle partie
movement-budget = Déplacement : { $count } { $count ->
    [one] point
   *[other] points
    }
numbered-choice = Choix { $number } : { $choice }
card-polite-excuse-name = Excuse polie
fog-police-hidden = La police est hors de vue.
"#,
        )
        .unwrap();
        Self(path)
    }
}
impl Drop for CatalogFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn drive_until(app: &mut App, mut ready: impl FnMut(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.update();
        if ready(app) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "Fluent assets or text did not become ready"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn displayed(app: &App, entity: Entity) -> &str {
    &app.world().get::<Text>(entity).unwrap().0
}

#[test]
fn fluent_assets_support_fallback_plurals_content_and_live_language_switching() {
    let fixture = CatalogFixture::new();
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: fixture.0.to_string_lossy().into_owned(),
            ..default()
        },
        GameLocalizationPlugin,
    ));
    app.insert_resource(
        Locale::new("en-US".parse().unwrap()).with_default("en-US".parse().unwrap()),
    );
    let menu = app
        .world_mut()
        .spawn((Text::new(""), TranslatedText(msg("ui-new-game"))))
        .id();
    let count = app
        .world_mut()
        .spawn((
            Text::new(""),
            TranslatedText(msg("movement-budget").arg("count", 1)),
        ))
        .id();
    let fallback = app
        .world_mut()
        .spawn((Text::new(""), TranslatedText(msg("ui-quit"))))
        .id();
    let nested = app
        .world_mut()
        .spawn((
            Text::new(""),
            TranslatedText(msg("numbered-choice").arg("number", 2).arg(
                "choice",
                content("card", "polite_excuse", "name", "Polite Excuse"),
            )),
        ))
        .id();
    let literal = app
        .world_mut()
        .spawn((Text::new(""), TranslatedText(UiText::from("@ui-new-game"))))
        .id();

    // Both saved legacy narration and current structured events must hide actors before translation.
    let data = GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
    let map = &data.maps[0];
    let source = msg("core-turn-the-police-are-at")
        .arg("node-id", map.start.as_str())
        .arg("v0", "Secret destination");
    let concealed = fog_message(&source, map, |_| false);
    let legacy = fog_message(
        &UiText::from(format!(
            "The Police are at {}.",
            map.node(&map.start).unwrap().name
        )),
        map,
        |_| false,
    );
    assert_eq!(fog_message(&source, map, |_| true), source);
    let hidden = app
        .world_mut()
        .spawn((Text::new(""), TranslatedText(concealed)))
        .id();
    let hidden_legacy = app
        .world_mut()
        .spawn((Text::new(""), TranslatedText(legacy)))
        .id();

    // Embedded English is readable before asynchronous asset loading finishes.
    app.update();
    assert_eq!(displayed(&app, menu), "New Game");
    drive_until(&mut app, |app| {
        !app.world().resource::<Localization>().is_empty()
    });
    assert_eq!(displayed(&app, count), "Travel up to 1 point");
    assert_eq!(displayed(&app, nested), "2. Polite Excuse");
    assert_eq!(displayed(&app, literal), "@ui-new-game");

    app.world_mut().resource_mut::<Locale>().requested = "fr".parse().unwrap();
    drive_until(&mut app, |app| displayed(app, menu) == "Nouvelle partie");
    assert_eq!(displayed(&app, count), "Déplacement : 1 point");
    assert_eq!(displayed(&app, nested), "Choix 2 : Excuse polie");
    assert_eq!(displayed(&app, fallback), "Quit");
    assert_eq!(displayed(&app, hidden), "La police est hors de vue.");
    assert_eq!(displayed(&app, hidden_legacy), "La police est hors de vue.");
    assert!(!displayed(&app, hidden).contains("Secret destination"));
    assert_eq!(displayed(&app, literal), "@ui-new-game");
    assert!(!displayed(&app, nested).contains(['\u{2068}', '\u{2069}']));

    // A changed message updates the same entity, using numeric Fluent plural selection.
    app.world_mut().get_mut::<TranslatedText>(count).unwrap().0 =
        msg("movement-budget").arg("count", 2);
    app.update();
    assert_eq!(displayed(&app, count), "Déplacement : 2 points");

    // An unavailable language falls back to English, and a second switch uses the loaded assets.
    app.world_mut().resource_mut::<Locale>().requested = "de".parse().unwrap();
    drive_until(&mut app, |app| displayed(app, menu) == "New Game");
    assert_eq!(displayed(&app, nested), "2. Polite Excuse");
    app.world_mut().resource_mut::<Locale>().requested = "fr".parse().unwrap();
    drive_until(&mut app, |app| displayed(app, menu) == "Nouvelle partie");
    assert_eq!(displayed(&app, nested), "Choix 2 : Excuse polie");
}
