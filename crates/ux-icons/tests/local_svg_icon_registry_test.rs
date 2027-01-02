//! tests/Unit/Registry/LocalSvgIconRegistryTest.php: names and assertions
//! are PHPUnit's; the data providers' cases are `#[case]`s.
//!
//! Upstream: symfony/ux-icons tests/Unit/Registry/LocalSvgIconRegistryTest.php

use rstest::{fixture, rstest};
use symfony_finder::embedded;
use symfony_ux_icons::icon_factory::IconFactory;
use symfony_ux_icons::icon_registry_interface::IconRegistryInterface;
use symfony_ux_icons::registry::local_svg_icon_registry::LocalSvgIconRegistry;

use crate::{fixture as fixture_path, pairs, strings};

const PATH: &str = "<path fill-rule=\"evenodd\" d=\"M7.5 6a4.5 4.5 0 1 1 9 0 4.5 4.5 0 0 1-9 0ZM3.751 20.105a8.25 8.25 0 0 1 16.498 0 .75.75 0 0 1-.437.695A18.683 18.683 0 0 1 12 22.5c-2.786 0-5.433-.608-7.812-1.7a.75.75 0 0 1-.437-.695Z\" clip-rule=\"evenodd\"></path>";

/// `registry()`.
#[fixture]
fn registry() -> LocalSvgIconRegistry {
    LocalSvgIconRegistry::new(
        IconFactory::new(),
        fixture_path("svg").to_string_lossy(),
        Vec::new(),
    )
}

/// `validSvgProvider()`.
#[rstest]
#[case("valid1", PATH.to_owned())]
#[case("valid2", PATH.to_owned())]
#[case("valid3", PATH.to_owned())]
#[case("valid4", format!("{PATH}{PATH}"))]
#[case("valid5", format!("{PATH}<g>{PATH}</g>"))]
fn testValidSvgs(
    registry: LocalSvgIconRegistry,
    #[case] name: &str,
    #[case] expected_content: String,
) {
    let icon = registry.get(name).unwrap();

    assert_eq!(expected_content, icon.inner_svg());
    assert_eq!(
        pairs(&strings(&[
            ("xmlns", "http://www.w3.org/2000/svg"),
            ("viewBox", "0 0 24 24"),
            ("fill", "currentColor"),
            ("class", "w-6 h-6"),
        ])),
        pairs(icon.attributes())
    );
}

/// `invalidSvgProvider()`.
#[rstest]
#[case("invalid1")]
#[case("invalid2")]
#[case("invalid3")]
#[case("invalid4")]
fn testInvalidSvgs(registry: LocalSvgIconRegistry, #[case] name: &str) {
    assert!(registry.get(name).unwrap_err().is_runtime());
}

fn images(sub: &str) -> String {
    format!("{}{sub}", fixture_path("images").to_string_lossy())
}

/// `provideIconSetPathsCases()`.
#[rstest]
#[case::no_iconset_path("icon", vec![], None)]
#[case::iconset_path(
    "ux:icon",
    vec![("ux", images(""))],
    Some("<circle aria-label=\"images/\" r=\"1\"></circle>")
)]
#[case::partial_iconset_path(
    "a:b:icon",
    vec![("a", images("/a/"))],
    Some("<circle aria-label=\"images/a/b/\" r=\"1\"></circle>")
)]
#[case::root_namespace_fallback_on_local(
    "a:icon",
    vec![],
    Some("<circle aria-label=\"icons/a/\" r=\"1\"></circle>")
)]
#[case::deep_namespace_refused("a:b:icon", vec![("a:b", images("/a/b"))], None)]
#[case::root_namespace_over_nested(
    "a:b:icon",
    vec![("a", images("/a")), ("a:b", images("/ab"))],
    Some("<circle aria-label=\"images/a/b/\" r=\"1\"></circle>")
)]
fn testIconSetPaths(
    #[case] name: &str,
    #[case] icon_set_paths: Vec<(&str, String)>,
    #[case] expected_content: Option<&str>,
) {
    let registry = LocalSvgIconRegistry::new(
        IconFactory::new(),
        fixture_path("icons").to_string_lossy(),
        icon_set_paths
            .into_iter()
            .map(|(prefix, path)| (prefix.to_owned(), path))
            .collect(),
    );

    match expected_content {
        None => {
            let error = registry.get(name).unwrap_err();
            assert!(error.is_runtime());
            let message = error.message();
            let prefix = format!("The icon \"{name}\" (");
            assert!(
                message.starts_with(&prefix) && message.ends_with(") does not exist."),
                "{message}"
            );
        }
        Some(expected) => {
            assert_eq!(expected, registry.get(name).unwrap().inner_svg());
        }
    }
}

/// The icon set of a bundle whose files are inside the program.
#[test]
fn testIconSetInsideTheProgram() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><g></g></svg>"#;
    embedded::embed("acme/icons/Resources/set/home.svg", svg);
    let directory = "vendor://acme/icons/DependencyInjection/../Resources/set";
    let registry = LocalSvgIconRegistry::new(
        IconFactory::new(),
        "/no/icons",
        vec![("acme".to_owned(), directory.to_owned())],
    );

    assert_eq!("<g></g>", registry.get("acme:home").unwrap().inner_svg());
}
