//! Port of tests/UXMapBundleTest.php.
//!
//! `extractDefaultRenderer()` and `extractRenderers()` read the private
//! `$default` and `$renderers` of the `Renderers` service with a bound
//! closure; the port reads them through `Renderers`' accessors. The
//! service's `Renderers` is made when it is first used (it needs the
//! factories of a `tagged_iterator`): the test makes it.
//!
//! Upstream: symfony/ux-map tests/UXMapBundleTest.php

#![expect(
    clippy::disallowed_types,
    reason = "renderers are shared services (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::sync::Arc;

use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_ux_map::dependency_injection::service_objects::DeferredRenderers;
use symfony_ux_map::php::RendererObject;
use symfony_ux_map::renderer::null_renderer::NullRenderer;
use symfony_ux_map::renderer::renderer_interface::RendererInterface;
use symfony_ux_map::renderer::renderers::Renderers;

use crate::test_kernel::{Use, Which, kernel};

#[rstest]
#[case::framework(Which::Framework)]
#[case::twig(Which::Twig)]
fn testBootKernel(#[case] which: Which) {
    let kernel = kernel(which, Use::Boot);
    kernel.boot().unwrap();

    assert!(
        kernel
            .get_bundles()
            .iter()
            .any(|(name, _)| name == "UXMapBundle")
    );
}

/// The `NullRenderer` of a renderer, if it is one.
fn null_renderer(renderer: &Arc<dyn RendererInterface>) -> Option<&NullRenderer> {
    let any: &dyn Any = renderer.as_ref();
    any.downcast_ref::<NullRenderer>()
}

#[rstest]
#[case::framework(Which::Framework)]
#[case::twig(Which::Twig)]
fn testNullRendererAsDefault(#[case] which: Which) {
    let expected_renderer = NullRenderer::new(vec![
        "symfony/ux-google-map".to_owned(),
        "symfony/ux-leaflet-map".to_owned(),
    ]);

    let kernel = kernel(which, Use::Boot);
    kernel.boot().unwrap();
    let container = kernel.get_container().unwrap();

    let renderers = container
        .get("test.ux_map.renderers", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let renderers = RendererObject::of(&renderers).expect("a RendererInterface");
    let any: &dyn Any = renderers.as_ref();
    let renderers: &Renderers = any
        .downcast_ref::<DeferredRenderers>()
        .expect("Renderers")
        .renderers()
        .unwrap();

    assert_eq!(
        Some(&expected_renderer),
        null_renderer(renderers.default_renderer()),
        "The default renderer should be a NullRenderer."
    );
    let all: Vec<(&[u8], Option<&NullRenderer>)> = renderers
        .renderers()
        .iter()
        .map(|(name, renderer)| (name.as_bytes(), null_renderer(renderer)))
        .collect();
    assert_eq!(
        vec![(b"default".as_slice(), Some(&expected_renderer))],
        all,
        "The renderers should only contain the main renderer, which is a NullRenderer."
    );
}
