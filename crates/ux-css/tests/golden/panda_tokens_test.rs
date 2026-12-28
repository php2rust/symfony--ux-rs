//! Port of `Symfony\UX\Css\Tests\Golden\PandaTokensTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaTokensTest.php

use std::sync::LazyLock;

use php_value::{PhpArray, Value};
use symfony_ux_css::engine::Engine;
use symfony_ux_css::engine::tokens::Tokens;

use crate::{at, json_file, key, text};

static ENGINE: LazyLock<Engine> =
    LazyLock::new(|| Engine::new(json_file("panda/configs/fixture.json")));

static EXPECTED: LazyLock<PhpArray> = LazyLock::new(|| json_file("panda/tokens.json"));

fn tokens() -> &'static Tokens {
    ENGINE.tokens().unwrap()
}

/// A section of the expected dictionary, which is not empty.
fn expected(section: &str) -> PhpArray {
    let expected = at(&EXPECTED, &[section]);
    assert!(!expected.is_empty());
    expected
}

#[test]
fn testVariablesMatchPanda() {
    for (name, var) in &expected("vars") {
        let name = key(name);
        assert_eq!(tokens().get_var(&name), Some(text(var)), "{name}");
    }
}

#[test]
fn testValuesMatchPanda() {
    for (name, value) in &expected("values") {
        let name = key(name);
        let actual = tokens().get_value(&name).unwrap();
        assert!(actual.identical(value), "{name}: {actual:?}, not {value:?}");
    }
}

#[test]
fn testCategoriesMatchPanda() {
    for (category, values) in &expected("categories") {
        let category = key(category);
        let actual = tokens().category_values(&category).unwrap();
        let values = values.as_array().unwrap();
        assert_eq!(actual.len(), values.len(), "{category}");
        for (name, value) in values {
            let name = key(name);
            assert_eq!(
                actual.get(&name).map(String::as_str),
                Some(text(value)),
                "{category}.{name}"
            );
        }
    }
}

#[test]
fn testColorPalettesMatchPanda() {
    let palettes = expected("colorPalettes");
    let names: Vec<String> = palettes.keys().map(key).collect();
    assert_eq!(tokens().color_palette_names(), names);
    for (name, values) in names.iter().zip(palettes.values()) {
        let actual = Value::Array(tokens().color_palette(name).unwrap().clone());
        assert!(actual.identical(values), "{name}: {actual:?}");
    }
}

#[test]
fn testCssVariablesMatchPanda() {
    let mut vars = PhpArray::new();
    for (condition, values) in tokens().vars() {
        vars.insert(condition.as_str(), Value::Array(values.clone()));
    }
    let vars = Value::Array(vars);
    assert!(
        vars.identical(&Value::Array(expected("cssVars"))),
        "{vars:?}"
    );
}
