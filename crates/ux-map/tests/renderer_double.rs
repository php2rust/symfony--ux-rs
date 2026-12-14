//! PHPUnit's mock of `RendererInterface` in the Twig tests
//! (`self::createMock(RendererInterface::class)`): a renderer that
//! records the arguments of each `renderMap()` call and returns a fixed
//! string, so a test can check `->with($map, $attributes)` and
//! `->expects(self::once())` after the render.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the container holds the renderer as a shared service (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Value};
use symfony_ux_map::Error;
use symfony_ux_map::map::Map;
use symfony_ux_map::php::RendererObject;
use symfony_ux_map::renderer::renderer_interface::RendererInterface;

/// `->willReturn('<div data-controller="@symfony/ux-foobar-map"></div>')`.
pub const RETURNED: &str = "<div data-controller=\"@symfony/ux-foobar-map\"></div>";

/// One `renderMap($map, $attributes)` call.
#[derive(Debug, Clone)]
pub struct RenderMapCall {
    /// `$map`, as `assertEquals()` compares it (all its properties).
    pub map: String,
    /// `$attributes`.
    pub attributes: PhpArray,
}

/// The mock.
#[derive(Debug, Default)]
pub struct RendererDouble {
    calls: Mutex<Vec<RenderMapCall>>,
}

impl RendererDouble {
    /// A new mock, and its value for `$container->set()`.
    pub fn new() -> (Arc<Self>, Value) {
        let double = Arc::new(Self::default());
        let renderer: Arc<dyn RendererInterface> = double.clone();
        (double, RendererObject::value(renderer))
    }

    /// The `renderMap()` calls so far.
    pub fn calls(&self) -> Vec<RenderMapCall> {
        self.calls.lock().expect("calls").clone()
    }
}

impl RendererInterface for RendererDouble {
    fn render_map(&self, map: &mut Map, attributes: &PhpArray) -> Result<String, Error> {
        self.calls.lock().expect("calls").push(RenderMapCall {
            map: format!("{map:?}"),
            attributes: attributes.clone(),
        });
        Ok(RETURNED.to_owned())
    }

    fn to_php_string(&self) -> String {
        String::new()
    }
}

/// `$map`, as [`RenderMapCall::map`] holds it.
pub fn expected_map(map: &Map) -> String {
    format!("{map:?}")
}
