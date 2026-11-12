# Localization

The GUI loads Fluent bundles through `bevy_fluent`. English is the default and
fallback language. Choose a language at launch without changing game data:

```sh
HOSTILE_TAKEOVER_LOCALE=fr ./target/release/hostile_takeover
```

Each language has a folder under `assets/locales/`. For example, a partial French
translation can start with `assets/locales/fr/main.ftl.ron`:

```ron
(locale: "fr", resources: ["ui.ftl", "content.ftl"])
```

Its `ui.ftl` can translate interface messages independently:

```fluent
ui-new-game = Nouvelle partie
ui-back = Retour
movement-budget = Déplacement : { $count } { $count ->
    [one] point
   *[other] points
    }
```

Its `content.ftl` can override text authored in the rules data:

```fluent
card-polite-excuse-name = Excuse polie
```

Missing interface messages fall back to the English bundle. Missing content
translations fall back to the text in `assets/data`; do not copy or translate
those JSON files to add a language. Partial bundles only need to list files that
actually exist. English interface, rules narration, and story text are in
`ui.ftl`, `core.ftl`, and `dialogue.ftl`, respectively.

Use explicit `msg("stable-id")` calls in Rust, with typed arguments for variable
values. Preserve existing message IDs and variable names. Numbers must remain
numeric arguments so Fluent can choose plural forms. Translate the whole message
pattern, including punctuation and word order, instead of concatenating English
fragments. Plain strings, including strings starting with `@`, are literal text.
Fluent functions such as `NUMBER()` and `DATETIME()` are not registered by this
integration; the shipped catalogs do not call them.

`TranslatedText` retains the original message and arguments on each text entity.
Changing the Bevy `Locale` resource updates those entities without replacing the
UI or changing game state. The embedded English catalog keeps text visible while
assets load. Language changes affect presentation, not dice, decks, or exam order.

New history entries and dice results retain message IDs and arguments when saved.
Older saves with plain-text history still load; those historical lines remain
literal. Concealing a threat outside sight produces a localized notice for both
legacy and structured history. The English prefixes in the legacy parser identify
old saved lines; they are not new display text.

Check locale files without launching Bevy or loading the city:

```sh
RUSTC_WRAPPER= cargo run --release -p ht_core --example check_locales --offline -- assets/locales
```

The checker exits with a failure status for invalid Fluent/RON, duplicate definitions
or locale tags, missing resources, unlisted top-level FTL files, unknown interface
IDs, broken references, unsupported functions, or argument names the game does not
supply. It inspects every plural branch. Partial translations may omit messages or
arguments; missing messages use the English fallback. Data content IDs may include
custom map or card IDs. Use Fluent terms (`-term-name`) for translation helpers.

Run the complete test suite with:

```sh
RUSTC_WRAPPER= cargo test --release --workspace --offline -j 1
```

The runtime integration test loads real Fluent assets from an isolated fixture,
switches between English and partial French, checks plural selection and nested
content, and checks fallback to English for missing messages or unsupported
languages. Narration tests also format actual campaign events and dice results
with Fluent's error reporting enabled, catching missing arguments and message IDs.
The French fixture is test data, not a shipped translation.
