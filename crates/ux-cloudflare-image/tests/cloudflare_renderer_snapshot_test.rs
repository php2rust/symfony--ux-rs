//! Upstream: symfony/ux-cloudflare-image tests/CloudflareRendererSnapshotTest.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::Value;
use rstest::rstest;
use symfony_ux_cloudflare_image::CloudflareProvider;
use symfony_ux_image::Layout;
use symfony_ux_image::provider::SharedProvider;
use symfony_ux_image::renderer::{RenderOptions, RenderOptionsArgs};
use symfony_ux_image::test::RendererSnapshotTestCase;

use crate::support::map;

/// The snapshot `CloudflareRendererSnapshotTest__<test> with data set
/// <name>__1.txt`.
macro_rules! snapshot {
    ($test:literal, $name:literal) => {
        include_str!(concat!(
            "data/snapshots/CloudflareRendererSnapshotTest__",
            $test,
            " with data set ",
            $name,
            "__1.txt"
        ))
    };
}

/// `provideOptions()`: the provider, the options, and the snapshots of
/// `testRenderedUrls` and `testRenderedPictureUrls`.
type Data = (SharedProvider, RenderOptions, &'static str, &'static str);

fn options(layout: Layout, operations: &[(&str, Value)]) -> RenderOptions {
    RenderOptions::new(RenderOptionsArgs {
        layout,
        width: Some(800),
        height: Some(450),
        operations: map(operations),
        ..RenderOptionsArgs::default()
    })
    .unwrap()
}

fn demo() -> SharedProvider {
    Arc::new(CloudflareProvider::new("cdn.example.com"))
}

fn constrained_layout_both_dimensions() -> Data {
    (
        demo(),
        options(Layout::Constrained, &[]),
        snapshot!("testRenderedUrls", "constrained layout, both dimensions"),
        snapshot!(
            "testRenderedPictureUrls",
            "constrained layout, both dimensions"
        ),
    )
}

fn full_width_layout_both_dimensions() -> Data {
    (
        demo(),
        options(Layout::FullWidth, &[]),
        snapshot!("testRenderedUrls", "full-width layout, both dimensions"),
        snapshot!(
            "testRenderedPictureUrls",
            "full-width layout, both dimensions"
        ),
    )
}

fn a_cloudflare_specific_operation() -> Data {
    let mut auto = php_value::PhpArray::new();
    auto.insert("gravity", Value::from("auto"));
    (
        demo(),
        options(Layout::Constrained, &[("cloudflare", Value::Array(auto))]),
        snapshot!("testRenderedUrls", "a Cloudflare-specific operation"),
        snapshot!("testRenderedPictureUrls", "a Cloudflare-specific operation"),
    )
}

#[rstest]
#[case::constrained_layout_both_dimensions(constrained_layout_both_dimensions())]
#[case::full_width_layout_both_dimensions(full_width_layout_both_dimensions())]
#[case::a_cloudflare_specific_operation(a_cloudflare_specific_operation())]
fn testRenderedUrls(#[case] data: Data) {
    let (provider, options, snapshot, _) = data;
    RendererSnapshotTestCase::test_rendered_urls(provider, &options, snapshot);
}

#[rstest]
#[case::constrained_layout_both_dimensions(constrained_layout_both_dimensions())]
#[case::full_width_layout_both_dimensions(full_width_layout_both_dimensions())]
#[case::a_cloudflare_specific_operation(a_cloudflare_specific_operation())]
fn testRenderedPictureUrls(#[case] data: Data) {
    let (provider, options, _, snapshot) = data;
    RendererSnapshotTestCase::test_rendered_picture_urls(provider, &options, snapshot);
}
