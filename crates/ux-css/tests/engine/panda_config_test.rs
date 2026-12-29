//! Port of `Symfony\UX\Css\Tests\Engine\PandaConfigTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/PandaConfigTest.php

use std::collections::BTreeMap;

use php_value::{PhpArray, php_array};
use symfony_ux_css::engine::panda_config::create;

use crate::{assert_same, at, json, json_file, key, text};

#[test]
fn testThePresetWithTheFixtureTokensAndConditionsIsTheFixtureConfig() {
    let fixture = json_file("panda/configs/fixture.json");
    let mut conditions = at(&fixture, &["conditions"]);
    let names: Vec<_> = conditions.keys().cloned().collect();
    for name in names {
        if !["materialTheme", "pastelTheme", "dark", "light"].contains(&key(&name).as_str()) {
            conditions.remove(&name);
        }
    }
    let config = create(&php_array! {
        "conditions" => conditions,
        "theme" => php_array! {
            "tokens" => at(&fixture, &["theme", "tokens"]),
            "semanticTokens" => at(&fixture, &["theme", "semanticTokens"]),
        },
    });

    for path in [
        &["utilities"][..],
        &["theme", "breakpoints"],
        &["theme", "containerSizes"],
        &["theme", "tokens"],
    ] {
        let (config, fixture) = (at(&config, path), at(&fixture, path));
        assert!(!fixture.is_empty());
        assert!(php_value::Value::Array(config).identical(&fixture.into()));
    }
    let sorted = |config: &PhpArray| -> BTreeMap<String, String> {
        let conditions = at(config, &["conditions"]);
        let conditions = conditions.iter();
        conditions
            .map(|(name, condition)| (key(name), format!("{condition:?}")))
            .collect()
    };
    assert_eq!(sorted(&config), sorted(&fixture));
}

#[test]
fn testProjectConditionsAreAddedOrReplaceTheDefaultOnes() {
    let config = create(&json(
        r#"{"conditions": {"dark": "[data-theme=dark] &", "print": "@media print"}}"#,
    ));
    let conditions = at(&config, &["conditions"]);
    let condition = |name: &str| text(conditions.get(&name.into()).unwrap());
    assert_eq!(condition("dark"), "[data-theme=dark] &");
    assert_eq!(condition("print"), "@media print");
    assert_eq!(condition("hover"), "&:is(:hover, [data-hover])");
}

#[test]
fn testProjectUtilitiesAreAddedOrMergedIntoTheDefaultOnes() {
    let config = create(&json(
        r#"{"utilities": {
            "scrollTargetGroup": {"values": ["none", "auto"]},
            "display": {"values": ["flex", "grid"]}
        }}"#,
    ));
    let class_name = |utility| {
        let utility = at(&config, &["utilities", utility]);
        text(utility.get(&"className".into()).unwrap()).to_owned()
    };
    assert_same(
        &at(&config, &["utilities", "scrollTargetGroup"]),
        r#"{"values": ["none", "auto"]}"#,
    );
    assert_eq!(class_name("display"), "d");
    assert_same(
        &at(&config, &["utilities", "display", "values"]),
        r#"["flex", "grid"]"#,
    );
    assert_eq!(class_name("color"), "c");
}

#[test]
fn testProjectBreakpointsReplaceTheDefaultOnes() {
    let config = create(&json(r#"{"theme": {"breakpoints": {"tablet": "48rem"}}}"#));
    assert_same(
        &at(&config, &["theme", "breakpoints"]),
        r#"{"tablet": "48rem"}"#,
    );
    assert!(at(&config, &["theme"]).contains_key(&"containerSizes".into()));
}

#[test]
fn testThereAreNoDefaultTokens() {
    let config = create(&PhpArray::new());
    assert!(!at(&config, &["theme"]).contains_key(&"tokens".into()));
}
