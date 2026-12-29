//! Port of `Symfony\UX\Css\Tests\Golden\PandaCaseLoaderTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaCaseLoaderTest.php

use crate::golden::panda_case::PandaCase;
use crate::golden::panda_case_loader::PandaCaseLoader;
use crate::{at, json, key};

fn case(id: &str) -> PandaCase {
    PandaCaseLoader::cases()
        .into_iter()
        .find(|case| case.id == id)
        .unwrap()
}

#[test]
fn testPerTestConfigsArePatchedOntoTheBaseConfig() {
    let case = case(
        "fixture::packages/core/__tests__/rule-processor.test.ts::js to css > at-rules pseudo conditions sorting::1",
    );
    let loader = PandaCaseLoader::default();
    let conditions = at(&loader.config_for(&case), &["conditions"]);
    let base = at(&loader.config("fixture"), &["conditions"]);

    assert_eq!(
        crate::text(conditions.get(&"custom".into()).unwrap()),
        "&[data-attr=\"custom\"]"
    );
    assert_eq!(conditions.get(&"hover".into()), base.get(&"hover".into()));
}

#[test]
fn testConfigPatchRemovesNullKeysSetsValuesAndRecurses() {
    let config = json(r#"{"a": {"b": 1, "c": 2}, "e": [1, 2], "f": 6}"#);
    let patch = json(
        r#"{"a": {"b": null, "c": {"$value": 3}, "d": {"$value": ["x"]}}, "e": {"$value": [5]}, "f": null}"#,
    );
    assert_eq!(
        PandaCaseLoader::apply_config_patch(config, &patch),
        json(r#"{"a": {"c": 3, "d": ["x"]}, "e": [5]}"#)
    );
}

#[test]
fn testConfigPatchRestoresTheKeyOrder() {
    let config = json(r#"{"tokens": {"borders": {"a": 1}, "colors": {"b": 2}}}"#);
    let patch = json(
        r#"{"tokens": {"shadows": {"$value": {"c": 3}}, "$order": ["colors", "shadows", "borders"]}}"#,
    );
    let patched = PandaCaseLoader::apply_config_patch(config, &patch);
    assert_eq!(
        patched,
        json(r#"{"tokens": {"colors": {"b": 2}, "shadows": {"c": 3}, "borders": {"a": 1}}}"#)
    );
    let keys: Vec<String> = at(&patched, &["tokens"]).keys().map(key).collect();
    assert_eq!(keys, ["colors", "shadows", "borders"]);
}

#[test]
fn testTypeErrorsExpectedInsideTheCallAreRecorded() {
    let case = case(
        "strict-tokens::sandbox/codegen/__tests__/scenarios/strict-tokens.test.ts::css > using inline token helper - in value::1",
    );
    assert!(case.expect_type_error);
}

#[test]
fn testTypeErrorsExpectedOnTheCallLineAreRecorded() {
    let case = case(
        "strict-tokens::sandbox/codegen/__tests__/scenarios/strict-tokens.test.ts::css > native CSS prop and value::6",
    );
    assert!(case.expect_type_error);
}
