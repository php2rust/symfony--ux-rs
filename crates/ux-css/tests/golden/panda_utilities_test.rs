//! Port of `Symfony\UX\Css\Tests\Golden\PandaUtilitiesTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaUtilitiesTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_ux_css::engine::panda_config;
use symfony_ux_css::engine::preset::base_transforms;
use symfony_ux_css::engine::tokens::{Tokens, TokensOptions};
use symfony_ux_css::engine::utilities::Utilities;

use crate::{at, json_file, key, text};

fn utilities() -> Utilities {
    let fixture = json_file("panda/configs/fixture.json");
    let config = panda_config::create(&php_array! {
        "theme" => php_array! {
            "tokens" => at(&fixture, &["theme", "tokens"]),
            "semanticTokens" => at(&fixture, &["theme", "semanticTokens"]),
        },
    });
    let tokens = Tokens::new(
        &at(&config, &["theme", "tokens"]),
        &at(&config, &["theme", "semanticTokens"]),
        &at(&config, &["theme", "breakpoints"]),
        TokensOptions::default(),
    )
    .unwrap();
    let config = at(&config, &["utilities"]);
    Utilities::new(&config, "_", tokens, base_transforms::all()).unwrap()
}

#[test]
fn testTransformMatchesPanda() {
    let utilities = utilities();
    let mut failures = Vec::new();
    let mut compared = 0;
    for (property, entries) in &json_file("panda/utilities.json") {
        let property = key(property);
        for entry in entries.as_array().unwrap().values() {
            let entry: Vec<&Value> = entry.as_array().unwrap().values().collect();
            let (value, class_name) = (entry[0], entry[1]);
            let styles = entry.get(2).copied().cloned();
            let layer = entry.get(3).map(|layer| text(layer));
            if layer == Some("compositions") {
                continue;
            }
            compared += 1;
            let transformed = utilities.transform(&property, value);
            let Value::String(_) = class_name else {
                // an array holds the message of Panda's error
                if transformed.is_ok() {
                    failures.push(format!("{property} {value:?}: no error"));
                }
                continue;
            };
            let transformed = match transformed {
                Ok(transformed) => transformed,
                Err(e) => {
                    failures.push(format!("{property} {value:?}: {e}"));
                    continue;
                }
            };
            let styles = styles.unwrap_or_else(|| Value::Array(PhpArray::new()));
            if transformed.class_name != text(class_name)
                || !Value::Array(transformed.styles.clone()).identical(&styles)
                || transformed.layer.as_deref() != layer
            {
                failures.push(format!(
                    "{property} {value:?}: {transformed:?}, not {class_name:?} {styles:?} {layer:?}"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {compared} differ\n{}",
        failures.len(),
        failures.join("\n")
    );
}
