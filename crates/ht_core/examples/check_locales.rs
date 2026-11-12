//! Check bevy_fluent bundles without starting Bevy or loading the city.
use fluent::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use fluent_syntax::ast;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    locale: String,
    resources: Vec<PathBuf>,
}
#[derive(Default, Clone)]
struct Pattern {
    variables: BTreeSet<String>,
    // Term arguments have their own scope, so only message references inherit caller arguments.
    references: BTreeSet<String>,
    messages: BTreeSet<String>,
    functions: BTreeSet<String>,
}
struct Catalog {
    locale: String,
    resources: Vec<Arc<FluentResource>>,
    patterns: BTreeMap<String, Pattern>,
}
fn reference(id: &str, attribute: Option<&ast::Identifier<&str>>, term: bool) -> String {
    format!(
        "{}{id}{}",
        if term { "-" } else { "" },
        attribute.map_or_else(String::new, |a| format!(".{}", a.name))
    )
}
impl Pattern {
    fn read(value: &ast::Pattern<&str>) -> Self {
        let mut result = Self::default();
        for element in &value.elements {
            if let ast::PatternElement::Placeable { expression } = element {
                result.expression(expression);
            }
        }
        result
    }
    fn expression(&mut self, value: &ast::Expression<&str>) {
        match value {
            ast::Expression::Inline(value) => self.inline(value),
            ast::Expression::Select { selector, variants } => {
                self.inline(selector);
                for variant in variants {
                    let pattern = Self::read(&variant.value);
                    self.variables.extend(pattern.variables);
                    self.references.extend(pattern.references);
                    self.messages.extend(pattern.messages);
                    self.functions.extend(pattern.functions);
                }
            }
        }
    }
    fn arguments(&mut self, args: &ast::CallArguments<&str>) {
        for value in &args.positional {
            self.inline(value);
        }
        for value in &args.named {
            self.inline(&value.value);
        }
    }
    fn inline(&mut self, value: &ast::InlineExpression<&str>) {
        match value {
            ast::InlineExpression::VariableReference { id } => {
                self.variables.insert(id.name.to_owned());
            }
            ast::InlineExpression::MessageReference { id, attribute } => {
                let key = reference(id.name, attribute.as_ref(), false);
                self.references.insert(key.clone());
                self.messages.insert(key);
            }
            ast::InlineExpression::TermReference {
                id,
                attribute,
                arguments,
            } => {
                self.references
                    .insert(reference(id.name, attribute.as_ref(), true));
                if let Some(args) = arguments {
                    self.arguments(args);
                }
            }
            ast::InlineExpression::FunctionReference { id, arguments } => {
                self.functions.insert(id.name.to_owned());
                self.arguments(arguments);
            }
            ast::InlineExpression::Placeable { expression } => self.expression(expression),
            _ => {}
        }
    }
}
impl Catalog {
    fn parse(locale: &str, sources: &[(&str, String)]) -> Result<Self, String> {
        // Let Fluent validate the language identifier, just as the runtime loader does.
        let mut validation: FluentBundle<Arc<FluentResource>> = FluentBundle::new(vec![
            locale
                .parse()
                .map_err(|_| format!("Invalid locale: {locale}"))?,
        ]);
        let mut resources = vec![];
        let mut patterns = BTreeMap::new();
        for (file, source) in sources {
            let resource = Arc::new(
                FluentResource::try_new(source.clone())
                    .map_err(|(_, errors)| format!("{file}: invalid Fluent syntax: {errors:?}"))?,
            );
            for entry in resource.entries() {
                let (id, value, attributes) = match entry {
                    ast::Entry::Message(message) => (
                        message.id.name.to_owned(),
                        message.value.as_ref(),
                        &message.attributes,
                    ),
                    ast::Entry::Term(term) => (
                        format!("-{}", term.id.name),
                        Some(&term.value),
                        &term.attributes,
                    ),
                    _ => continue,
                };
                if let Some(value) = value {
                    if patterns.insert(id.clone(), Pattern::read(value)).is_some() {
                        return Err(format!("{file}: duplicate pattern {id}"));
                    }
                }
                for attribute in attributes {
                    let key = format!("{id}.{}", attribute.id.name);
                    if patterns
                        .insert(key.clone(), Pattern::read(&attribute.value))
                        .is_some()
                    {
                        return Err(format!("{file}: duplicate pattern {key}"));
                    }
                }
            }
            validation
                .add_resource(resource.clone())
                .map_err(|errors| format!("{file}: duplicate definitions: {errors:?}"))?;
            resources.push(resource);
        }
        Ok(Self {
            locale: validation.locales[0].to_string(),
            resources,
            patterns,
        })
    }
    fn load(directory: &Path) -> Result<Self, String> {
        let manifest = directory.join("main.ftl.ron");
        let source = std::fs::read_to_string(&manifest)
            .map_err(|e| format!("{}: {e}", manifest.display()))?;
        let manifest: Manifest =
            ron::from_str(&source).map_err(|e| format!("{}: {e}", manifest.display()))?;
        let mut sources = vec![];
        for path in &manifest.resources {
            let full = directory.join(path);
            sources.push((
                full.to_string_lossy().into_owned(),
                std::fs::read_to_string(&full).map_err(|e| format!("{}: {e}", full.display()))?,
            ));
        }
        // The runtime loads raw FTL files too; forgetting the bundle entry would silently ignore them.
        for entry in std::fs::read_dir(directory).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().is_some_and(|e| e == "ftl")
                && !manifest.resources.iter().any(|r| directory.join(r) == path)
            {
                return Err(format!(
                    "{}: resource is not listed in main.ftl.ron",
                    path.display()
                ));
            }
        }
        let borrowed: Vec<_> = sources
            .iter()
            .map(|(name, source)| (name.as_str(), source.clone()))
            .collect();
        Self::parse(&manifest.locale, &borrowed)
    }
}
fn variables(
    key: &str,
    patterns: &BTreeMap<String, Pattern>,
    visiting: &mut BTreeSet<String>,
) -> Result<BTreeSet<String>, String> {
    if !visiting.insert(key.to_owned()) {
        return Err(format!("{key}: cyclic reference"));
    }
    let pattern = patterns
        .get(key)
        .ok_or_else(|| format!("{key}: missing message reference"))?;
    let mut result = pattern.variables.clone();
    for referenced in &pattern.messages {
        result.extend(variables(referenced, patterns, visiting)?);
    }
    visiting.remove(key);
    Ok(result)
}
fn content_arguments(id: &str) -> Option<BTreeSet<String>> {
    // memory_text supplies starting-money to authored memories; decoys have no arguments.
    // Other data content has no parameters. Custom data IDs are supported too.
    if id.starts_with("memory-") && !id.starts_with("memory-decoy-") {
        return Some(BTreeSet::from(["starting-money".into()]));
    }
    [
        "card-",
        "enemy-",
        "intent-",
        "system-",
        "law-",
        "place-",
        "country-",
        "action-",
        "node-type-",
        "housing-",
        "chapter-",
        "season-",
        "memory-",
        "exam-",
        "scenery-",
    ]
    .iter()
    .any(|prefix| id.starts_with(prefix))
    .then(BTreeSet::new)
}
fn check(catalog: &Catalog, english: &Catalog) -> Vec<String> {
    let mut errors = BTreeSet::new();
    let mut combined = english.patterns.clone();
    combined.extend(catalog.patterns.clone());
    let mut bundle: FluentBundle<Arc<FluentResource>> =
        FluentBundle::new(vec![catalog.locale.parse().unwrap()]);
    for resource in &english.resources {
        bundle.add_resource_overriding(resource.clone());
    }
    for resource in &catalog.resources {
        bundle.add_resource_overriding(resource.clone());
    }
    for (id, pattern) in &catalog.patterns {
        for function in &pattern.functions {
            errors.insert(format!(
                "{id}: {function}() is not registered by bevy_fluent"
            ));
        }
        for referenced in &pattern.references {
            if !combined.contains_key(referenced) {
                errors.insert(format!("{id}: missing reference {referenced}"));
            }
        }
        let actual = match variables(id, &combined, &mut BTreeSet::new()) {
            Ok(v) => v,
            Err(e) => {
                errors.insert(e);
                continue;
            }
        };
        if id.starts_with('-') {
            continue;
        }
        let expected = if english.patterns.contains_key(id) {
            match variables(id, &english.patterns, &mut BTreeSet::new()) {
                Ok(v) => v,
                Err(e) => {
                    errors.insert(e);
                    continue;
                }
            }
        } else if let Some(args) = content_arguments(id) {
            args
        } else {
            errors.insert(format!(
                "{id}: unknown interface message ID (use Fluent terms for translation helpers)"
            ));
            continue;
        };
        if !expected.is_superset(&actual) {
            errors.insert(format!(
                "{id}: unknown arguments {:?}; available arguments: {expected:?}",
                actual.difference(&expected).collect::<Vec<_>>()
            ));
        }
        // Omitted arguments are valid: translations need not mention every value supplied by the caller.
        let mut args = FluentArgs::new();
        for key in expected {
            args.set(key, FluentValue::from(2));
        }
        let (root, attribute) = id
            .split_once('.')
            .map_or((id.as_str(), None), |(root, attr)| (root, Some(attr)));
        let value = bundle
            .get_message(root)
            .and_then(|message| match attribute {
                Some(attr) => message.get_attribute(attr).map(|a| a.value()),
                None => message.value(),
            });
        if let Some(value) = value {
            let mut issues = vec![];
            let _ = bundle.format_pattern(value, Some(&args), &mut issues);
            for issue in issues {
                errors.insert(format!("{id}: {issue}"));
            }
        }
    }
    errors.into_iter().collect()
}
fn run(root: &Path) -> Result<(), Vec<String>> {
    let english = Catalog::load(&root.join("en-US")).map_err(|e| vec![e])?;
    if english.locale != "en-US" {
        return Err(vec![
            "en-US/main.ftl.ron must declare the en-US fallback locale".into(),
        ]);
    }
    if english.patterns.is_empty() {
        return Err(vec!["en-US: the fallback catalog is empty".into()]);
    }
    let mut folders: Vec<_> = std::fs::read_dir(root)
        .map_err(|e| vec![e.to_string()])?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| vec![e.to_string()])?;
    folders.retain(|p| p.is_dir());
    folders.sort();
    let mut errors = vec![];
    let mut locales = BTreeSet::new();
    for folder in folders {
        match Catalog::load(&folder) {
            Ok(catalog) => {
                if !locales.insert(catalog.locale.clone()) {
                    errors.push(format!(
                        "{}: duplicate locale {}",
                        folder.display(),
                        catalog.locale
                    ));
                }
                let issues = check(&catalog, &english);
                if issues.is_empty() {
                    println!(
                        "{}: {} patterns checked",
                        catalog.locale,
                        catalog.patterns.len()
                    );
                }
                errors.extend(
                    issues
                        .into_iter()
                        .map(|e| format!("{}: {e}", folder.display())),
                );
            }
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
fn main() -> ExitCode {
    let directory = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("assets/locales"));
    match run(&directory) {
        Ok(()) => ExitCode::SUCCESS,
        Err(errors) => {
            for error in errors {
                eprintln!("{error}");
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn catalog(locale: &str, text: &str) -> Catalog {
        Catalog::parse(locale, &[("test.ftl", text.to_owned())]).unwrap()
    }
    #[test]
    fn partial_translation_supports_plural_rules_terms_attributes_and_data_overrides() {
        let english = catalog(
            "en-US",
            "ui-count = { $count } points\nui-back = Back\nui-card = Card\n    .label = A card\n",
        );
        let translation = catalog(
            "fr",
            "-game = Jeu\nui-count = { -game } : { $count ->\n [one] un point\n *[other] { $count } points\n }\ncard-polite-excuse-name = Excuse polie\nui-card = Carte\n    .label = Une carte\n",
        );
        assert!(check(&translation, &english).is_empty());
    }
    #[test]
    fn missing_variables_are_detected_even_in_an_unselected_plural_branch() {
        let english = catalog("en-US", "ui-count = { $count } points\n");
        let translation = catalog(
            "fr",
            "ui-count = { $count ->\n [one] { $typo } point\n *[other] { $count } points\n }\n",
        );
        assert!(
            check(&translation, &english)
                .iter()
                .any(|e| e.contains("typo"))
        );
    }
    #[test]
    fn syntax_errors_and_duplicate_definitions_are_rejected() {
        assert!(Catalog::parse("en-US", &[("broken.ftl", "ui-broken = { $".into())]).is_err());
        let duplicate = Catalog::parse(
            "en-US",
            &[
                ("a.ftl", "ui-back = Back".into()),
                ("b.ftl", "ui-back = Again".into()),
            ],
        );
        assert!(matches!(duplicate,Err(error) if error.contains("duplicate")));
        let duplicate_attribute = Catalog::parse(
            "en-US",
            &[(
                "a.ftl",
                "ui-back = Back\n    .label = One\n    .label = Two".into(),
            )],
        );
        assert!(matches!(duplicate_attribute,Err(error) if error.contains("duplicate")));
    }
    #[test]
    fn unknown_ids_references_cycles_and_unsupported_functions_are_rejected() {
        let english = catalog("en-US", "ui-back = Back\nui-count = { $count } points\n");
        let translation = catalog(
            "fr",
            "ui-bcak = Retour\nui-back = { missing }\nui-count = { NUMBER($count) }\n",
        );
        let errors = check(&translation, &english).join("\n");
        assert!(
            errors.contains("unknown interface")
                && errors.contains("missing reference")
                && errors.contains("not registered")
        );
        let cyclic = catalog("fr", "ui-back = { ui-count }\nui-count = { ui-back }\n");
        assert!(
            check(&cyclic, &english)
                .iter()
                .any(|e| e.contains("cyclic"))
        );
    }
    struct TestDirectory(PathBuf);
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn manifest_errors_and_ignored_resources_are_reported_before_launch() {
        let root = TestDirectory(
            std::env::temp_dir().join(format!("ht_locale_checker_{}", std::process::id())),
        );
        let english = root.0.join("en-US");
        std::fs::create_dir_all(&english).unwrap();
        let manifest = english.join("main.ftl.ron");
        std::fs::write(&manifest, r#"(locale: "en-US", resources: ["ui.ftl"])"#).unwrap();
        assert!(Catalog::load(&english).is_err());
        std::fs::write(english.join("ui.ftl"), "ui-back = Back").unwrap();
        assert!(run(&root.0).is_ok());
        std::fs::write(english.join("forgotten.ftl"), "ui-quit = Quit").unwrap();
        assert!(matches!(Catalog::load(&english),Err(error) if error.contains("not listed")));
        std::fs::remove_file(english.join("forgotten.ftl")).unwrap();
        let duplicate = root.0.join("another-folder");
        std::fs::create_dir_all(&duplicate).unwrap();
        std::fs::write(
            duplicate.join("main.ftl.ron"),
            r#"(locale: "en-us", resources: ["ui.ftl"])"#,
        )
        .unwrap();
        std::fs::copy(english.join("ui.ftl"), duplicate.join("ui.ftl")).unwrap();
        assert!(
            run(&root.0)
                .unwrap_err()
                .iter()
                .any(|e| e.contains("duplicate locale"))
        );
        std::fs::remove_dir_all(&duplicate).unwrap();
        std::fs::write(&manifest, r#"(locale: "fr", resources: ["ui.ftl"])"#).unwrap();
        assert!(
            run(&root.0)
                .unwrap_err()
                .iter()
                .any(|e| e.contains("must declare"))
        );
        std::fs::write(&manifest, r#"(locale: "en-US", resources: [])"#).unwrap();
        std::fs::remove_file(english.join("ui.ftl")).unwrap();
        assert!(
            run(&root.0)
                .unwrap_err()
                .iter()
                .any(|e| e.contains("fallback catalog is empty"))
        );
    }
}
