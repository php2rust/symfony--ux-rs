//! Port of tests/Integration/BundleInitializationTest.php.
//!
//! Upstream: symfony/ux-image tests/Integration/BundleInitializationTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps its kernel and the one-at-a-time lock until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::Value;
use symfony_ux_image::{GenerateOptions, ImageTransformation};

use crate::kernel_case::Case;

const CLASS: &str = "Symfony\\UX\\Image\\Tests\\Integration\\BundleInitializationTest";

/// `putenv('UX_IMAGE_DSN=...')` and `$_ENV`/`$_SERVER['UX_IMAGE_DSN']`.
fn set_dsn(case: &Case, dsn: &str) {
    let mut globals = case.globals();
    globals.putenv(format!("UX_IMAGE_DSN={dsn}").as_bytes());
    globals.env.insert("UX_IMAGE_DSN", Value::from(dsn));
    globals.server.insert("UX_IMAGE_DSN", Value::from(dsn));
}

#[test]
fn testTheContainerCompilesWithNoBridgeInstalledAndTheNullProviderIsActive() {
    let case = Case::booted(CLASS, "bare");

    let provider = case.provider();
    assert_eq!("null", provider.get_name());
    assert_eq!(
        "hero.jpg",
        provider
            .generate_url(&ImageTransformation::new("hero.jpg").unwrap())
            .unwrap()
    );
    assert!(!case.has("ux_image.provider_factory.cloudflare"));
    assert!(!case.has("ux_image.provider_factory.cloudinary"));
    assert!(!case.has("ux_image.provider_factory.imagor"));
    assert!(!case.has("ux_image.provider_factory.imgix"));
    assert!(!case.has("ux_image.provider_factory.ipx"));
    assert!(!case.has("ux_image.provider_factory.keycdn"));
}

#[test]
fn testTheContainerCompilesWithABridgeAvailableAndItsProviderBecomesActive() {
    let case = Case::booted(CLASS, "test");

    assert_eq!("fake", case.provider().get_name());
}

#[test]
fn testAnEnvPlaceholderDsnResolvingToTheNullSchemeStillReachesTheNullProvider() {
    let case = Case::new(CLASS);
    set_dsn(&case, "null://null");
    case.boot("env_placeholder").unwrap();

    assert_eq!("null", case.provider().get_name());
}

#[test]
fn testAnUnsetDefaultingEnvPlaceholderDsnFallsBackToTheNullProviderAtRuntime() {
    let case = Case::booted(CLASS, "default_placeholder");

    let provider = case.provider();
    assert_eq!("null", provider.get_name());
    assert_eq!(
        "hero.jpg",
        provider
            .generate_url(&ImageTransformation::new("hero.jpg").unwrap())
            .unwrap()
    );
}

#[test]
fn testAnUnresolvedEnvPlaceholderDsnStillResolvesTheActiveProviderAtRuntime() {
    let case = Case::new(CLASS);
    set_dsn(&case, "fake://default");
    case.boot("env_placeholder").unwrap();

    assert_eq!("fake", case.provider().get_name());
}

#[test]
fn testAPresetOperationsKeyNamingNoInstalledProviderFailsAtCompileTime() {
    let case = Case::new(CLASS);
    let error = case.boot("preset_typo").unwrap_err();

    assert_eq!(
        "Symfony\\UX\\Image\\Exception\\InvalidArgumentException",
        error.class()
    );
    assert_eq!(
        "The \"ux_image.presets.hero.operations\" option has a \"cloudfare\" key, which is not an installed image provider (installed: \"fake\", \"null\").",
        error.message()
    );
}

#[test]
fn testAPresetFitCanComeFromAnEnvVar() {
    let case = Case::new(CLASS);
    case.globals()
        .server
        .insert("UX_IMAGE_FIT", Value::from("contain"));
    case.boot("preset_env_fit").unwrap();
    let url = case
        .url_generator()
        .generate(
            "/hero.jpg",
            GenerateOptions {
                preset: Some("thumbnail".to_owned()),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert!(url.contains("fit=contain"), "{url}");
}

#[test]
fn testTheBundleWorksWithoutTwig() {
    let case = Case::booted(CLASS, "no_twig");

    assert!(!case.has("ux_image.twig_runtime"));
    assert!(!case.has(".ux_image.twig_component.image"));
    assert_eq!(
        "/uploads/og.jpg",
        case.url_generator()
            .generate(
                "/uploads/og.jpg",
                GenerateOptions {
                    width: Some(1200),
                    height: Some(630),
                    ..GenerateOptions::default()
                },
            )
            .unwrap()
    );
}
