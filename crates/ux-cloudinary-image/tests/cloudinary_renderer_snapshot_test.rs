//! Upstream: symfony/ux-cloudinary-image tests/CloudinaryRendererSnapshotTest.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::Value;
use rstest::rstest;
use symfony_ux_cloudinary_image::CloudinaryProvider;
use symfony_ux_image::Layout;
use symfony_ux_image::provider::SharedProvider;
use symfony_ux_image::renderer::{RenderOptions, RenderOptionsArgs};
use symfony_ux_image::test::RendererSnapshotTestCase;

use crate::support::map;

/// The snapshot `CloudinaryRendererSnapshotTest__<test> with data set
/// <name>__1.txt`.
macro_rules! snapshot {
    ($test:literal, $name:literal) => {
        include_str!(concat!(
            "data/snapshots/CloudinaryRendererSnapshotTest__",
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
    Arc::new(CloudinaryProvider::new(
        "demo",
        Some("https://example.com"),
        None,
    ))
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

fn upload_delivery_constrained_layout_both_dimensions() -> Data {
    (
        Arc::new(CloudinaryProvider::new("demo", None, None)),
        options(Layout::Constrained, &[]),
        snapshot!(
            "testRenderedUrls",
            "upload delivery, constrained layout, both dimensions"
        ),
        snapshot!(
            "testRenderedPictureUrls",
            "upload delivery, constrained layout, both dimensions"
        ),
    )
}

fn a_cloudinary_specific_operation() -> Data {
    let mut auto = php_value::PhpArray::new();
    auto.insert("g", Value::from("auto"));
    (
        demo(),
        options(Layout::Constrained, &[("cloudinary", Value::Array(auto))]),
        snapshot!("testRenderedUrls", "a Cloudinary-specific operation"),
        snapshot!("testRenderedPictureUrls", "a Cloudinary-specific operation"),
    )
}

#[rstest]
#[case::constrained_layout_both_dimensions(constrained_layout_both_dimensions())]
#[case::full_width_layout_both_dimensions(full_width_layout_both_dimensions())]
#[case::upload_delivery_constrained_layout_both_dimensions(
    upload_delivery_constrained_layout_both_dimensions()
)]
#[case::a_cloudinary_specific_operation(a_cloudinary_specific_operation())]
fn testRenderedUrls(#[case] data: Data) {
    let (provider, options, snapshot, _) = data;
    RendererSnapshotTestCase::test_rendered_urls(provider, &options, snapshot);
}

#[rstest]
#[case::constrained_layout_both_dimensions(constrained_layout_both_dimensions())]
#[case::full_width_layout_both_dimensions(full_width_layout_both_dimensions())]
#[case::upload_delivery_constrained_layout_both_dimensions(
    upload_delivery_constrained_layout_both_dimensions()
)]
#[case::a_cloudinary_specific_operation(a_cloudinary_specific_operation())]
fn testRenderedPictureUrls(#[case] data: Data) {
    let (provider, options, _, snapshot) = data;
    RendererSnapshotTestCase::test_rendered_picture_urls(provider, &options, snapshot);
}
