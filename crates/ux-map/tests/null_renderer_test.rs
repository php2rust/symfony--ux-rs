//! Port of `Symfony\UX\Map\Tests\Renderer\NullRendererTest`.
//!
//! Upstream: symfony/ux-map tests/Renderer/NullRendererTest.php

use php_value::php_array;
use rstest::rstest;
use symfony_ux_map::error::LOGIC_EXCEPTION;
use symfony_ux_map::map::Map;
use symfony_ux_map::renderer::null_renderer::NullRenderer;
use symfony_ux_map::renderer::renderer_interface::RendererInterface;

use crate::support::expect_error;

#[rstest]
#[case::no_bridges(
    "You must install at least one bridge package to use the Symfony UX Map component.",
    vec![]
)]
#[case::one_bridge(
    "You must install at least one bridge package to use the Symfony UX Map component.\nTry running \"composer require symfony/ux-leaflet-map\".",
    vec!["symfony/ux-leaflet-map"]
)]
#[case::two_bridges(
    "You must install at least one bridge package to use the Symfony UX Map component.\nTry running \"composer require symfony/ux-leaflet-map\" or \"composer require symfony/ux-google-map\".",
    vec!["symfony/ux-leaflet-map", "symfony/ux-google-map"]
)]
fn testRenderMap(#[case] expected_exception_message: &str, #[case] bridges: Vec<&str>) {
    let renderer = NullRenderer::new(bridges.into_iter().map(String::from).collect());

    expect_error(
        renderer.render_map(&mut Map::default(), &php_array![]),
        LOGIC_EXCEPTION,
        Some(expected_exception_message),
    );
}
