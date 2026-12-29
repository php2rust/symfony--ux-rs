//! Port of `Symfony\UX\Css\Tests\CvaTest`.
//!
//! Upstream: symfony/ux-css tests/CvaTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the runtime shares its generator and validator"
)]

use std::collections::HashMap;
use std::iter;
use std::sync::Arc;

use indexmap::IndexMap;
use php_value::{PhpArray, PhpObject, Value, php_array};
use symfony_ux_css::css_class_list::{Classes, CssClassList};
use symfony_ux_css::cva::Cva;
use symfony_ux_css::engine::Engine;
use symfony_ux_css::engine::class_name_generator::{ClassNameGenerator, ClassNameTables};
use symfony_ux_css::engine::cva_recipe::CvaRecipe;
use symfony_ux_css::twig::css_runtime::{CssRuntime, ServiceClosure};
use symfony_ux_css::validation::StyleValidator;
use twig::ErrorKind;

use crate::json;

/// `self::BUTTON`.
fn button() -> PhpArray {
    json(
        r#"{
            "base": {"color": "red"},
            "variants": {
                "size": {"sm": {"px": "1"}, "lg": {"px": "2"}},
                "tone": {"a": {"bg": "a"}, "b": {"bg": "b"}}
            },
            "defaultVariants": {"size": "sm"},
            "compoundVariants": [{"size": "lg", "tone": "b", "css": {"p": "3"}}]
        }"#,
    )
}

fn generator() -> Arc<ClassNameGenerator> {
    let texts = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    };
    Arc::new(ClassNameGenerator::new(ClassNameTables {
        shorthands: texts(&[
            ("px", "paddingInline"),
            ("py", "paddingBlock"),
            ("p", "padding"),
            ("bg", "background"),
        ]),
        condition_names: iter::once("_hover".to_owned()).collect(),
        breakpoint_keys: ["base", "sm", "md"].map(str::to_owned).to_vec(),
        class_names: IndexMap::new(),
        separator: "_".to_owned(),
        prefix: String::new(),
    }))
}

fn runtime(generator: &Arc<ClassNameGenerator>) -> CssRuntime {
    CssRuntime::new(Arc::clone(generator), None, None, None)
}

fn debug_runtime(generator: &Arc<ClassNameGenerator>) -> CssRuntime {
    let engine = Engine::from_project_config(&PhpArray::new());
    let validator = Arc::new(StyleValidator::new(Arc::new(engine)));
    let validator: ServiceClosure<StyleValidator> = Box::new(move || Ok(Arc::clone(&validator)));
    CssRuntime::new(Arc::clone(generator), Some(validator), None, None)
}

fn table(recipe: &CvaRecipe, generator: &ClassNameGenerator) -> HashMap<String, Classes> {
    let combinations = recipe.combinations(256).unwrap().unwrap_or_default();
    combinations
        .iter()
        .map(|combination| {
            let styles = recipe.resolve(combination, generator).unwrap();
            (
                recipe.key(combination).unwrap(),
                generator.classes(&styles).unwrap(),
            )
        })
        .collect()
}

fn class_names(classes: &CssClassList) -> Vec<String> {
    let classes = classes.to_php_string().unwrap().to_string();
    classes.trim().split(' ').map(str::to_owned).collect()
}

fn apply(cva: &Cva, props: &PhpArray) -> Vec<String> {
    class_names(&cva.apply(props).unwrap())
}

fn names(generator: &ClassNameGenerator, styles: &str) -> Vec<String> {
    generator
        .classes(&json(styles))
        .unwrap()
        .into_keys()
        .collect()
}

#[test]
fn testApplyReturnsTheClassesOfTheResolvedStyles() {
    let generator = generator();
    let cva = runtime(&generator).cva(&button()).unwrap();
    let classes = apply(&cva, &php_array! { "size" => "lg", "tone" => "a" });
    let expected = r#"{"color": "red", "paddingInline": "2", "background": "a"}"#;
    assert_eq!(classes, names(&generator, expected));
}

#[test]
fn testAPrecomputedEntryIsReturnedAsIs() {
    let recipe = CvaRecipe::from_config(&button()).unwrap();
    let props = php_array! { "size" => "lg" };
    let sentinel = Classes::from([("sentinel".to_owned(), "sentinel".to_owned())]);
    let table = HashMap::from([(recipe.key(&props).unwrap(), sentinel)]);
    let cva = Cva::new(recipe, table, runtime(&generator()), false);
    assert_eq!(apply(&cva, &props), ["sentinel"]);
}

#[test]
fn testTheTableAndTheRuntimeGiveTheSameClasses() {
    let generator = generator();
    let runtime = runtime(&generator);
    let recipe = CvaRecipe::from_config(&button()).unwrap();
    let combinations = recipe.combinations(256).unwrap().unwrap();
    let table = table(&recipe, &generator);
    assert!(table.len() > 1);
    let with_table = Cva::new(recipe, table, runtime.clone(), false);
    let without_table = runtime.cva(&button()).unwrap();
    for combination in combinations {
        let mut reversed: Vec<_> = combination
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        reversed.reverse();
        for props in [combination, reversed.into_iter().collect()] {
            assert_eq!(apply(&with_table, &props), apply(&without_table, &props));
        }
    }
}

#[test]
fn testInDebugAnUndeclaredPropIsARuntimeError() {
    let cva = debug_runtime(&generator()).cva(&button()).unwrap();
    let error = cva.apply(&php_array! { "shape" => "round" }).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert!(
        String::from_utf8_lossy(error.message())
            .contains("The cva() variant \"shape\" is not declared")
    );
}

#[test]
fn testInDebugAnUndeclaredValueIsARuntimeErrorEvenWhenItsKeyIsInTheTable() {
    let generator = generator();
    let recipe = CvaRecipe::from_config(&button()).unwrap();
    let cva = debug_runtime(&generator)
        .compiled_cva(&button(), recipe.id(), || table(&recipe, &generator))
        .unwrap();
    let cva = cva.downcast_ref::<Cva>().unwrap();
    let error = cva.apply(&php_array! { "tone" => "zz" }).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Runtime);
    assert!(
        String::from_utf8_lossy(error.message())
            .contains("The value \"zz\" of the cva() variant \"tone\" is not declared")
    );
}

#[test]
fn testOutsideDebugAnUndeclaredValueSelectsNoStyles() {
    let generator = generator();
    let cva = runtime(&generator).cva(&button()).unwrap();
    let classes = apply(&cva, &php_array! { "size" => "xl" });
    assert_eq!(classes, names(&generator, r#"{"color": "red"}"#));
}

#[test]
fn testEachPropCombinationKeepsItsOwnClassesAcrossCalls() {
    let cva = runtime(&generator()).cva(&button()).unwrap();
    let large = apply(&cva, &php_array! { "size" => "lg", "tone" => "a" });
    let small = apply(&cva, &php_array! { "size" => "sm", "tone" => "b" });
    let large_again = apply(&cva, &php_array! { "size" => "lg", "tone" => "a" });
    let undeclared = apply(&cva, &php_array! { "size" => "xl" });
    assert_eq!(large, ["color_red", "padding-inline_2", "background_a"]);
    assert_eq!(small, ["color_red", "padding-inline_1", "background_b"]);
    assert_eq!(large, large_again);
    assert_eq!(undeclared, ["color_red"]);
}

#[test]
fn testAPropValueOfAnotherTypeDoesNotReuseTheClassesOfTheFirstCall() {
    let config = json(
        r#"{"base": {"color": "red"}, "variants": {"tone": {"1": {"bg": "a"}, "true": {"bg": "b"}}}}"#,
    );
    let cva = runtime(&generator()).cva(&config).unwrap();
    let integer = apply(&cva, &php_array! { "tone" => 1 });
    let boolean = apply(&cva, &php_array! { "tone" => true });
    let string = apply(&cva, &php_array! { "tone" => "1" });
    assert_eq!(integer, ["color_red", "background_a"]);
    assert_eq!(boolean, ["color_red", "background_b"]);
    assert_eq!(string, ["color_red", "background_a"]);
}

/// A `\Closure`.
#[derive(Debug)]
struct Closure;

impl PhpObject for Closure {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

#[test]
fn testAPropValueThatCannotBeSerializedStillSelectsNoStyles() {
    let cva = runtime(&generator()).cva(&button()).unwrap();
    let classes = apply(&cva, &php_array! { "tone" => Value::new_object(Closure) });
    assert_eq!(classes, ["color_red", "padding-inline_1"]);
}

#[test]
fn testCompiledCvaReusesTheInstanceOfAnId() {
    let runtime = runtime(&generator());
    let compiled = |id| runtime.compiled_cva(&button(), id, HashMap::new).unwrap();
    let (first, second, other) = (compiled("id"), compiled("id"), compiled("other"));
    assert!(Arc::ptr_eq(&first, &second));
    assert!(!Arc::ptr_eq(&first, &other));
}
