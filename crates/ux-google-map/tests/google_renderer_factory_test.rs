//! Port of `Symfony\UX\Map\Bridge\Google\Tests\GoogleRendererFactoryTest`.
//!
//! Upstream: symfony/ux-google-map tests/GoogleRendererFactoryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the icon renderer is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use rstest::rstest;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use symfony_ux_google_map::renderer::GoogleRendererFactory;
use symfony_ux_map::icon::ux_icon_renderer::UxIconRenderer;
use symfony_ux_map::test::renderer_factory_test_case;

/// `createRendererFactory()`.
fn create_renderer_factory() -> GoogleRendererFactory {
    GoogleRendererFactory::new(
        StimulusHelper::new(None),
        Arc::new(UxIconRenderer::new(None)),
        None,
    )
}

#[rstest]
#[case::_0(true, "google://GOOGLE_MAPS_API_KEY@default")]
#[case::_1(false, "somethingElse://login:apiKey@default")]
fn testSupports(#[case] expected: bool, #[case] dsn: &str) {
    renderer_factory_test_case::test_supports(&create_renderer_factory(), expected, dsn);
}

#[rstest]
#[case::_0(
    "google://*******************@default/?v=weekly&libraries%5B0%5D=maps&libraries%5B1%5D=marker",
    "google://GOOGLE_MAPS_API_KEY@default"
)]
#[case::_1(
    "google://*******************@default/?v=quartly&libraries%5B0%5D=maps&libraries%5B1%5D=marker",
    "google://GOOGLE_MAPS_API_KEY@default?v=quartly"
)]
#[case::_2(
    "google://*******************@default/?v=quartly&libraries%5B0%5D=maps&libraries%5B1%5D=marker&libraries%5B2%5D=geometry",
    "google://GOOGLE_MAPS_API_KEY@default?v=quartly&libraries[]=geometry"
)]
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
