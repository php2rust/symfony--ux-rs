//! Port of `Symfony\UX\Map\Tests\Renderer\RendererTest`, with recording
//! test doubles in place of PHPUnit's mocks.
//!
//! Upstream: symfony/ux-map tests/Renderer/RendererTest.php

#![expect(
    clippy::disallowed_types,
    reason = "renderers and factories are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::PhpArray;
use symfony_ux_map::Error;
use symfony_ux_map::error::UNSUPPORTED_SCHEME_EXCEPTION;
use symfony_ux_map::map::Map;
use symfony_ux_map::renderer::dsn::Dsn;
use symfony_ux_map::renderer::renderer::Renderer;
use symfony_ux_map::renderer::renderer_factory_interface::RendererFactoryInterface;
use symfony_ux_map::renderer::renderer_interface::RendererInterface;

use crate::support::expect_error;

/// A renderer mock without expectations.
#[derive(Debug)]
pub struct MockRenderer {
    /// What `renderMap()` returns.
    pub output: &'static str,
    /// How many times `renderMap()` was called.
    pub calls: AtomicUsize,
}

impl MockRenderer {
    pub fn new(output: &'static str) -> Arc<Self> {
        Arc::new(Self {
            output,
            calls: AtomicUsize::new(0),
        })
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl RendererInterface for MockRenderer {
    fn render_map(&self, _map: &mut Map, _attributes: &PhpArray) -> Result<String, Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.output.to_owned())
    }

    fn to_php_string(&self) -> String {
        String::new()
    }
}

/// A renderer factory mock.
struct MockFactory {
    supports: bool,
    renderer: Option<Arc<MockRenderer>>,
    supports_calls: AtomicUsize,
    create_calls: AtomicUsize,
}

impl RendererFactoryInterface for MockFactory {
    fn create(&self, _dsn: &Dsn) -> Result<Arc<dyn RendererInterface>, Error> {
        self.create_calls.fetch_add(1, Ordering::SeqCst);
        let renderer = self.renderer.clone().expect("create() is not expected");
        Ok(renderer)
    }

    fn supports(&self, _dsn: &Dsn) -> bool {
        self.supports_calls.fetch_add(1, Ordering::SeqCst);
        self.supports
    }
}

#[test]
fn testUnsupportedSchemeException() {
    let renderer = Renderer::new(vec![]);
    expect_error(
        renderer.from_string("scheme://default"),
        UNSUPPORTED_SCHEME_EXCEPTION,
        Some("The renderer \"scheme\" is not supported."),
    );
}

#[test]
fn testSupportedFactory() {
    let two_renderer = MockRenderer::new("");
    let one_factory = Arc::new(MockFactory {
        supports: false,
        renderer: None,
        supports_calls: AtomicUsize::new(0),
        create_calls: AtomicUsize::new(0),
    });
    let two_factory = Arc::new(MockFactory {
        supports: true,
        renderer: Some(Arc::clone(&two_renderer)),
        supports_calls: AtomicUsize::new(0),
        create_calls: AtomicUsize::new(0),
    });
    let renderer = Renderer::new(vec![
        Arc::clone(&one_factory) as Arc<dyn RendererFactoryInterface>,
        Arc::clone(&two_factory) as Arc<dyn RendererFactoryInterface>,
    ]);

    let created = renderer.from_string("scheme://default").unwrap();

    let expected: Arc<dyn RendererInterface> = two_renderer;
    assert!(Arc::ptr_eq(&expected, &created));
    assert_eq!(1, one_factory.supports_calls.load(Ordering::SeqCst));
    assert_eq!(1, two_factory.supports_calls.load(Ordering::SeqCst));
    assert_eq!(1, two_factory.create_calls.load(Ordering::SeqCst));
}
