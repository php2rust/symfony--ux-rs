//! Port of `Symfony\UX\Css\Tests\Golden\PandaDefaultTokensTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaDefaultTokensTest.php

use php_value::php_array;
use symfony_ux_css::dependency_injection::panda_config_converter::{CATEGORIES, convert};
use symfony_ux_css::engine::Engine;
use symfony_ux_css::resources::PANDA_TOKENS;

use crate::{at, json_file, key};

#[test]
fn testTheDefaultTokensHaveTheValuesPandaGivesThem() {
    let config = php_array! { "tokens" => at(&PANDA_TOKENS, &["tokens"]) };
    let engine = Engine::from_project_config(&convert(&config).unwrap());
    let tokens = engine.tokens().unwrap();
    let mut compared = 0;
    for (name, value) in &at(&json_file("panda/tokens.json"), &["values"]) {
        let name = key(name);
        let category = name.split('.').next().unwrap();
        let Some(ours) = tokens.get_value(&name).filter(|value| !value.is_null()) else {
            continue;
        };
        if CATEGORIES.contains(&category) {
            assert!(value.identical(ours), "{name}: {ours:?} is not {value:?}");
            compared += 1;
        }
    }
    assert!(compared > 400, "{compared}");
}
