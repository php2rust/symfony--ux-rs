//! Port of `Symfony\UX\Map\Bridge\Leaflet\Tests\LeafletRendererFactoryTest`.
//!
//! Upstream: symfony/ux-leaflet-map tests/LeafletRendererFactoryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the icon renderer is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use rstest::rstest;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_ux_leaflet_map::renderer::LeafletRendererFactory;
use symfony_ux_map::icon::ux_icon_renderer::UxIconRenderer;
use symfony_ux_map::test::renderer_factory_test_case;

/// `createRendererFactory()`.
fn create_renderer_factory() -> LeafletRendererFactory {
    LeafletRendererFactory::new(
        StimulusHelper::new(None),
        Arc::new(UxIconRenderer::new(None)),
    )
}

#[rstest]
#[case::_0(true, "leaflet://default")]
#[case::_1(false, "foo://default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    renderer_factory_test_case::test_supports(&create_renderer_factory(), expected, dsn);
}

#[rstest]
#[case::_0("leaflet://default", "leaflet://default")]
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
