//! Port of `Symfony\UX\Map\Tests\Renderer\NullRendererFactoryTest`.
//!
//! Upstream: symfony/ux-map tests/Renderer/NullRendererFactoryTest.php

use rstest::rstest;
use symfony_ux_map::renderer::null_renderer_factory::NullRendererFactory;
use symfony_ux_map::test::renderer_factory_test_case;

/// `createRendererFactory()`.
fn create_renderer_factory() -> NullRendererFactory {
    NullRendererFactory::default()
}

#[rstest]
#[case::_0(true, "null://null")]
#[case::_1(true, "null://foobar")]
#[case::_2(false, "google://GOOGLE_MAPS_API_KEY@default")]
#[case::_3(false, "leaflet://default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    renderer_factory_test_case::test_supports(&create_renderer_factory(), expected, dsn);
}

#[rstest]
#[case::_0("null://null", "null://null")]
fn testCreate(#[case] expected: &str, #[case] dsn: &str) {
    renderer_factory_test_case::test_create(&create_renderer_factory(), expected, dsn);
}

#[rstest]
#[case::_0("somethingElse://foo@default")]
fn testUnsupportedSchemeException(#[case] dsn: &str) {
    renderer_factory_test_case::test_unsupported_scheme_exception(
        &create_renderer_factory(),
        dsn,
        None,
    );
}
