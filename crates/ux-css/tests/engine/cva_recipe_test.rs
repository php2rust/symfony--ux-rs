//! Port of `Symfony\UX\Css\Tests\Engine\CvaRecipeTest`.
//!
//! Upstream: symfony/ux-css tests/Engine/CvaRecipeTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_css::engine::cva_recipe::CvaRecipe;
use symfony_ux_css::exception::Error;

use crate::engine::class_name_generator_test::merge_generator;
use crate::{assert_same, assert_same_list, json};

const BUTTON: &str = r#"{
    "base": {"color": "red"},
    "variants": {
        "size": {"sm": {"px": "1"}, "lg": {"px": "2"}},
        "tone": {"a": {"bg": "a"}, "b": {"bg": "b"}}
    },
    "defaultVariants": {"size": "sm"}
}"#;

const TWO_VARIANTS: &str = r#"{"variants": {"a": {"y": {"px": "1"}}, "b": {"x": {"px": "2"}}}}"#;

fn recipe(config: &str) -> CvaRecipe {
    CvaRecipe::from_config(&json(config)).unwrap()
}

/// `$recipe->resolve($props, $this->generator())`.
fn resolve(recipe: &CvaRecipe, props: &PhpArray) -> PhpArray {
    recipe.resolve(props, &merge_generator()).unwrap()
}

/// Checks what props, as JSON, resolve to.
#[track_caller]
fn assert_resolves(recipe: &CvaRecipe, props: &str, expected: &str) {
    assert_same(&resolve(recipe, &json(props)), expected);
}

fn key(recipe: &CvaRecipe, props: &str) -> String {
    recipe.key(&json(props)).unwrap()
}

#[test]
fn testBaseAloneResolvesToBase() {
    let recipe = recipe(r#"{"base": {"color": "red", "px": "1"}}"#);
    assert_resolves(&recipe, "[]", r#"{"color": "red", "px": "1"}"#);
}

#[test]
fn testDefaultVariantsApplyWhenAPropIsNullOrMissing() {
    let recipe = recipe(BUTTON);
    let expected = r#"{"color": "red", "paddingInline": "1"}"#;
    assert_resolves(&recipe, "[]", expected);
    assert_resolves(&recipe, r#"{"size": null}"#, expected);
}

#[test]
fn testAnUndeclaredValueReplacesTheDefaultAndAddsNothing() {
    assert_resolves(&recipe(BUTTON), r#"{"size": "xl"}"#, r#"{"color": "red"}"#);
}

#[test]
fn testVariantsMergeInComputedOrder() {
    let recipe = recipe(TWO_VARIANTS);
    let expected = r#"{"paddingInline": "1"}"#;
    assert_resolves(&recipe, r#"{"b": "x", "a": "y"}"#, expected);
    let expected = r#"{"paddingInline": "2"}"#;
    assert_resolves(&recipe, r#"{"a": "y", "b": "x"}"#, expected);
}

#[test]
fn testDefaultedVariantsKeepTheirPlaceWhenAPropReplacesThem() {
    let mut config = json(TWO_VARIANTS);
    config.insert("defaultVariants", php_array! { "a" => "y" }.into());
    let recipe = CvaRecipe::from_config(&config).unwrap();
    let expected = r#"{"paddingInline": "2"}"#;
    assert_resolves(&recipe, r#"{"b": "x", "a": "y"}"#, expected);
}

#[test]
fn testVariantNamesAreLookedUpAsStrings() {
    let recipe = recipe(
        r#"{"variants": {
            "disabled": {"true": {"color": "a"}, "false": {"color": "b"}},
            "level": {"1": {"display": "flex"}}
        }}"#,
    );
    assert_resolves(&recipe, r#"{"disabled": true}"#, r#"{"color": "a"}"#);
    assert_resolves(&recipe, r#"{"disabled": "true"}"#, r#"{"color": "a"}"#);
    assert_resolves(&recipe, r#"{"disabled": false}"#, r#"{"color": "b"}"#);
    for level in ["1", "\"1\"", "1.0"] {
        let props = format!("{{\"level\": {level}}}");
        assert_resolves(&recipe, &props, r#"{"display": "flex"}"#);
    }
}

#[test]
fn testAPropValueThatJavaScriptCannotPrintSelectsNothing() {
    let recipe = recipe(r#"{"variants": {"level": {"1": {"display": "flex"}}}}"#);
    let infinite = php_array! { "level" => f64::INFINITY };
    assert!(resolve(&recipe, &infinite).is_empty());
    assert_resolves(&recipe, r#"{"level": ["a"]}"#, "[]");
}

#[test]
fn testCompoundVariantsMatchLikeStrictEquality() {
    let recipe = recipe(
        r#"{
            "variants": {
                "disabled": {"true": [], "false": []},
                "level": {"1": [], "2": []},
                "size": {"sm": [], "md": [], "lg": []}
            },
            "compoundVariants": [
                {"disabled": true, "css": {"display": "flex"}},
                {"level": 1, "css": {"color": "red"}},
                {"size": ["sm", "lg"], "css": {"bg": "blue"}}
            ]
        }"#,
    );
    assert_resolves(&recipe, r#"{"disabled": true}"#, r#"{"display": "flex"}"#);
    assert_resolves(&recipe, r#"{"disabled": "true"}"#, "[]");
    assert_resolves(&recipe, r#"{"level": 1}"#, r#"{"color": "red"}"#);
    assert_resolves(&recipe, r#"{"level": 1.0}"#, r#"{"color": "red"}"#);
    assert_resolves(&recipe, r#"{"level": "1"}"#, "[]");
    assert_resolves(&recipe, r#"{"size": "sm"}"#, r#"{"bg": "blue"}"#);
    assert_resolves(&recipe, r#"{"size": "lg"}"#, r#"{"bg": "blue"}"#);
    assert_resolves(&recipe, r#"{"size": "md"}"#, "[]");
}

#[test]
fn testCompoundVariantsMergeAfterTheVariantsInDeclarationOrder() {
    let recipe = recipe(
        r#"{
            "base": {"color": "red"},
            "variants": {"size": {"sm": {"color": "blue"}}},
            "compoundVariants": [
                {"size": "sm", "css": {"color": "green", "px": "1"}},
                {"size": "sm", "css": {"color": "purple"}}
            ]
        }"#,
    );
    let expected = r#"{"color": "purple", "paddingInline": "1"}"#;
    assert_resolves(&recipe, r#"{"size": "sm"}"#, expected);
}

#[test]
fn testPropsThatResolveAlikeHaveTheSameKey() {
    let recipe = recipe(BUTTON);
    let default = key(&recipe, "[]");
    assert_eq!(key(&recipe, r#"{"size": null}"#), default);
    assert_eq!(key(&recipe, r#"{"tone": "c"}"#), default);
    assert_eq!(key(&recipe, r#"{"size": "sm", "other": "x"}"#), default);
    assert_ne!(key(&recipe, r#"{"size": "lg"}"#), default);
}

#[test]
fn testPropsInAnotherOrderHaveTheSameKeyWhenTheOrderDoesNotMatter() {
    let recipe = recipe(BUTTON);
    assert_eq!(
        key(&recipe, r#"{"tone": "a", "size": "lg"}"#),
        key(&recipe, r#"{"size": "lg", "tone": "a"}"#)
    );
}

#[test]
fn testPropsInAnotherOrderHaveAnotherKey() {
    let recipe = recipe(TWO_VARIANTS);
    assert_ne!(
        key(&recipe, r#"{"b": "x", "a": "y"}"#),
        key(&recipe, r#"{"a": "y", "b": "x"}"#)
    );
}

#[test]
fn testCompoundMatchesAreInTheKey() {
    let recipe = recipe(
        r#"{
            "variants": {"disabled": {"true": []}},
            "compoundVariants": [{"disabled": true, "css": {"display": "flex"}}]
        }"#,
    );
    assert_ne!(
        key(&recipe, r#"{"disabled": true}"#),
        key(&recipe, r#"{"disabled": "true"}"#)
    );
}

#[track_caller]
fn assert_combinations(config: &str, expected: &str) {
    let combinations = recipe(config).combinations(256).unwrap().unwrap();
    assert_same_list(combinations, expected);
}

#[test]
fn testCombinationsCoverEveryValueInCanonicalOrder() {
    assert_combinations(
        BUTTON,
        r#"[
        {"size": "sm"}, {"size": "sm", "tone": "a"}, {"size": "sm", "tone": "b"},
        {"size": "lg"}, {"size": "lg", "tone": "a"}, {"size": "lg", "tone": "b"}
    ]"#,
    );
}

#[test]
fn testCombinationsTypeValuesNaturally() {
    assert_combinations(
        r#"{
        "variants": {
            "disabled": {"true": [], "false": []},
            "level": {"1": [], "1.5": [], "01": [], "": []}
        },
        "defaultVariants": {"disabled": false, "level": 1}
    }"#,
        r#"[
        {"disabled": true, "level": 1}, {"disabled": true, "level": 1.5},
        {"disabled": true, "level": "01"}, {"disabled": true, "level": ""},
        {"disabled": false, "level": 1}, {"disabled": false, "level": 1.5},
        {"disabled": false, "level": "01"}, {"disabled": false, "level": ""}
    ]"#,
    );
}

#[test]
fn testCombinationsKeepIntegerLikeVariantNames() {
    let recipe = recipe(r#"{"variants": {"1": {"x": {"px": "1"}}, "tone": {"a": {"bg": "a"}}}}"#);
    let combinations = recipe.combinations(256).unwrap().unwrap();
    assert_same_list(
        combinations.clone(),
        r#"[[], {"tone": "a"}, {"1": "x"}, {"1": "x", "tone": "a"}]"#,
    );
    assert_same(
        &resolve(&recipe, &combinations[3]),
        r#"{"paddingInline": "1", "background": "a"}"#,
    );
    let last = recipe.key(&combinations[3]).unwrap();
    assert_eq!(key(&recipe, r#"{"1": "x", "tone": "a"}"#), last);
    assert_ne!(key(&recipe, r#"{"tone": "a"}"#), last);
}

#[test]
fn testIntegerLikeVariantNamesComeFirstInTheComputedOrder() {
    let recipe = recipe(r#"{"variants": {"b": {"y": {"px": "2"}}, "1": {"x": {"px": "1"}}}}"#);
    let expected = r#"{"paddingInline": "2"}"#;
    assert_resolves(&recipe, r#"{"b": "y", "1": "x"}"#, expected);
    assert_eq!(
        key(&recipe, r#"{"1": "x", "b": "y"}"#),
        key(&recipe, r#"{"b": "y", "1": "x"}"#)
    );
}

#[test]
fn testCombinationsAreNullOverTheLimit() {
    let recipe = recipe(BUTTON);
    assert!(recipe.combinations(5).unwrap().is_none());
    assert_eq!(recipe.combinations(6).unwrap().unwrap().len(), 6);
}

#[test]
fn testStylesListsBaseVariantsAndCompoundCss() {
    let mut config = json(BUTTON);
    config.insert(
        "compoundVariants",
        json(r#"[{"size": "lg", "tone": "a", "css": {"display": "flex"}}]"#).into(),
    );
    let recipe = CvaRecipe::from_config(&config).unwrap();
    assert_same_list(
        recipe.styles().into_iter().cloned(),
        r#"[{"color": "red"}, {"px": "1"}, {"px": "2"}, {"bg": "a"}, {"bg": "b"}, {"display": "flex"}]"#,
    );
}

/// The expected id is what PHP gives for
/// `hash('xxh128', serialize(self::BUTTON))`.
#[test]
fn testIdHashesTheConfig() {
    assert_eq!(recipe(BUTTON).id(), "bdb259eb31eef1dab3460be2e69211c9");
}

#[test]
fn testUndeclaredReportsUnknownNamesAndValues() {
    let mut config = json(BUTTON);
    if let Some(Value::Array(variants)) = config.get_mut(&"variants".into()) {
        variants.insert("disabled", json(r#"{"true": []}"#).into());
    }
    let recipe = CvaRecipe::from_config(&config).unwrap();
    let undeclared = |props| recipe.undeclared(&json(props)).unwrap();
    assert_eq!(undeclared("[]"), None);
    let declared = r#"{"size": "lg", "tone": null, "disabled": true}"#;
    assert_eq!(undeclared(declared), None);
    for (props, name) in [
        (r#"{"size": "lg", "color": "x"}"#, "\"color\""),
        (r#"{"size": "xl"}"#, "\"xl\""),
        (r#"{"disabled": false}"#, "\"false\""),
        (r#"{"tone": ["a"]}"#, "\"tone\""),
    ] {
        assert!(undeclared(props).unwrap().contains(name));
    }
}

#[rstest]
#[case::unknown_top_level_key(r#"{"slots":[]}"#, r#""slots""#)]
#[case::base_not_a_hash(r#"{"base":"red"}"#, r#""base""#)]
#[case::base_is_a_list(r#"{"base":["red"]}"#, r#""base""#)]
#[case::variants_not_a_hash(r#"{"variants":"size"}"#, r#""variants""#)]
#[case::variant_not_a_hash(r#"{"variants":{"size":"sm"}}"#, r#""size""#)]
#[case::variant_value_not_a_hash(r#"{"variants":{"size":{"sm":"px"}}}"#, r#""size.sm""#)]
#[case::variant_value_is_a_list(r#"{"variants":{"size":{"sm":["px"]}}}"#, r#""size.sm""#)]
#[case::defaultvariants_not_a_hash(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"defaultVariants":"sm"}"#, r#""defaultVariants""#)]
#[case::default_of_an_undeclared_variant(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"defaultVariants":{"tone":"a"}}"#, r#""tone""#)]
#[case::default_with_an_undeclared_value(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"defaultVariants":{"size":"xl"}}"#, r#""xl""#)]
#[case::default_that_is_a_list(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"defaultVariants":{"size":["sm"]}}"#, r#""size""#)]
#[case::default_that_is_null(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"defaultVariants":{"size":null}}"#, r#""size""#)]
#[case::default_boolean_of_a_non_boolean_name(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"defaultVariants":{"size":true}}"#, r#""true""#)]
#[case::compoundvariants_not_a_list(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":{"a":{"css":[]}}}"#, r#""compoundVariants""#)]
#[case::compound_not_a_hash(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":["size"]}"#, r#""compoundVariants""#)]
#[case::compound_without_css(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":[{"size":"sm"}]}"#, r#""css""#)]
#[case::compound_css_not_a_hash(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":[{"size":"sm","css":"x"}]}"#, r#""css""#)]
#[case::compound_of_an_undeclared_variant(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":[{"tone":"a","css":[]}]}"#, r#""tone""#)]
#[case::compound_with_an_undeclared_value(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":[{"size":"xl","css":[]}]}"#, r#""xl""#)]
#[case::compound_with_an_undeclared_list_value(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":[{"size":["sm","xl"],"css":[]}]}"#, r#""xl""#)]
#[case::compound_number_of_an_undeclared_name(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":[{"level":2,"css":[]}]}"#, r#""2""#)]
#[case::compound_boolean_of_an_undeclared_name(r#"{"variants":{"size":{"sm":[],"lg":[]},"disabled":{"true":[]},"level":{"1":[]}},"compoundVariants":[{"disabled":false,"css":[]}]}"#, r#""false""#)]
fn testInvalidConfigsAreRejected(#[case] config: &str, #[case] message: &str) {
    match CvaRecipe::from_config(&json(config)) {
        Err(Error::InvalidStyle(actual)) => assert!(actual.contains(message), "{actual}"),
        other => panic!("not an invalid style: {other:?}"),
    }
}

#[test]
fn testBooleansAndNumbersAreAcceptedForTheirNames() {
    let recipe = recipe(
        r#"{
            "variants": {"disabled": {"true": [], "false": []}, "level": {"1": []}},
            "defaultVariants": {"disabled": false, "level": 1.0},
            "compoundVariants": [{"disabled": true, "level": [1, "1"], "css": {"color": "red"}}]
        }"#,
    );
    assert_resolves(&recipe, r#"{"disabled": true}"#, r#"{"color": "red"}"#);
}
