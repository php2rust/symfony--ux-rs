//! Port of `Symfony\UX\Css\Tests\Golden\PandaValidationTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaValidationTest.php

use std::collections::HashMap;
#[expect(clippy::disallowed_types, reason = "the validator shares its engine")]
use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_ux_css::engine::Engine;
use symfony_ux_css::exception::Error;
use symfony_ux_css::validation::StyleValidator;

use crate::golden::panda_case_loader::PandaCaseLoader;

/// `styles()`.
fn styles(inputs: &PhpArray) -> Vec<&PhpArray> {
    let mut styles = Vec::new();
    for input in inputs.values() {
        match input {
            Value::Array(items) if items.is_list() => {
                styles.extend(items.values().filter_map(Value::as_array));
            }
            Value::Array(style) => styles.push(style),
            _ => {}
        }
    }
    styles.retain(|style| !style.is_empty() && !style.is_list());
    styles
}

#[expect(clippy::disallowed_types, reason = "the validator shares its engine")]
fn validator(name: &str) -> StyleValidator {
    let config = PandaCaseLoader::default().config(name);
    let is_strict = |option: &str| config.get(&option.into()).is_some_and(Value::is_truthy);
    let (tokens, property_values) = (is_strict("strictTokens"), is_strict("strictPropertyValues"));
    StyleValidator::new(Arc::new(Engine::new(config)))
        .strict_tokens(tokens)
        .strict_property_values(property_values)
}

/// Upstream runs this test once for each case.
#[test]
fn testTheValidationRejectsWhatPandaTypesReject() {
    let mut validators: HashMap<String, StyleValidator> = HashMap::new();
    let mut failures = Vec::new();
    let mut checked = 0;
    for case in PandaCaseLoader::cases() {
        // Panda's types reject an undefined item, recorded as null: Twig has
        // no undefined
        if case.kind != "codegen-css"
            || case.unsupported.is_some()
            || (case.expect_type_error && case.undefined_values)
        {
            continue;
        }
        checked += 1;
        let validator = validators
            .entry(case.config.clone())
            .or_insert_with(|| validator(&case.config));
        let mut errors = Vec::new();
        for styles in styles(&case.inputs) {
            match validator.validate(styles) {
                Ok(()) => {}
                Err(Error::InvalidStyle(message)) => errors.push(message),
                Err(e) => failures.push(format!("{}: {e}", case.id)),
            }
        }
        if errors.is_empty() == case.expect_type_error {
            failures.push(format!(
                "{}: {errors:?}, see {}",
                case.id,
                case.source_location()
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(checked > 100, "{checked}");
}
