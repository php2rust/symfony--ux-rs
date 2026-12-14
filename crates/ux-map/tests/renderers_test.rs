//! Port of `Symfony\UX\Map\Tests\Renderer\RenderersTest`, with recording
//! test doubles in place of PHPUnit's mocks.
//!
//! Upstream: symfony/ux-map tests/Renderer/RenderersTest.php

#![expect(
    clippy::disallowed_types,
    reason = "renderers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpString, php_array};
use symfony_ux_map::error::LOGIC_EXCEPTION;
use symfony_ux_map::map::{Map, MapArgs};
use symfony_ux_map::renderer::renderer_interface::RendererInterface;
use symfony_ux_map::renderer::renderers::Renderers;

use crate::renderer_test::MockRenderer;
use crate::support::expect_error;

/// `[$name => $renderer]`.
fn named(name: &str, renderer: &Arc<MockRenderer>) -> (PhpString, Arc<dyn RendererInterface>) {
    (
        PhpString::from(name),
        Arc::clone(renderer) as Arc<dyn RendererInterface>,
    )
}

/// `new Map(rendererName: $name)`.
fn map_for(renderer_name: &str) -> Map {
    Map::from_args(MapArgs {
        renderer_name: Some(PhpString::from(renderer_name)),
        ..MapArgs::default()
    })
    .unwrap()
}

#[test]
fn testConstructWithoutRenderers() {
    expect_error(
        Renderers::new(vec![]),
        LOGIC_EXCEPTION,
        Some(
            "\"Symfony\\UX\\Map\\Renderer\\Renderers\" must have at least one renderer configured.",
        ),
    );
}

#[test]
fn testRenderMapWithDefaultRenderer() {
    let default_renderer =
        MockRenderer::new("<div data-controller=\"@symfony/ux-default-map\"></div>");

    let renderers = Renderers::new(vec![named("default", &default_renderer)]).unwrap();

    assert_eq!(
        "<div data-controller=\"@symfony/ux-default-map\"></div>",
        renderers
            .render_map(&mut Map::default(), &php_array![])
            .unwrap()
    );
    assert_eq!(1, default_renderer.calls());
}

#[test]
fn testRenderMapWithCustomRenderer() {
    let default_renderer = MockRenderer::new("");
    let custom_renderer =
        MockRenderer::new("<div data-controller=\"@symfony/ux-custom-map\"></div>");

    let renderers = Renderers::new(vec![
        named("default", &default_renderer),
        named("custom", &custom_renderer),
    ])
    .unwrap();

    assert_eq!(
        "<div data-controller=\"@symfony/ux-custom-map\"></div>",
        renderers
            .render_map(&mut map_for("custom"), &php_array![])
            .unwrap()
    );
    assert_eq!(0, default_renderer.calls());
    assert_eq!(1, custom_renderer.calls());
}

#[test]
fn testRenderMapWithUnknownRenderer() {
    let default_renderer = MockRenderer::new("");

    let renderers = Renderers::new(vec![named("default", &default_renderer)]).unwrap();

    expect_error(
        renderers.render_map(&mut map_for("unknown"), &php_array![]),
        LOGIC_EXCEPTION,
        Some("The \"unknown\" renderer does not exist (available renderers: \"default\")."),
    );
    assert_eq!(0, default_renderer.calls());
}
