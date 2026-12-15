//! Upstream: symfony/ux-imgix-image tests/ImgixRendererSnapshotTest.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::Value;
use rstest::rstest;
use symfony_ux_image::Layout;
use symfony_ux_image::provider::SharedProvider;
use symfony_ux_image::renderer::{RenderOptions, RenderOptionsArgs};
use symfony_ux_image::test::RendererSnapshotTestCase;
use symfony_ux_imgix_image::ImgixProvider;

use crate::support::map;

/// The snapshot `ImgixRendererSnapshotTest__<test> with data set
/// <name>__1.txt`.
macro_rules! snapshot {
    ($test:literal, $name:literal) => {
        include_str!(concat!(
            "data/snapshots/ImgixRendererSnapshotTest__",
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
    Arc::new(ImgixProvider::new("demo.imgix.net", None))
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

fn an_imgix_specific_operation() -> Data {
    let mut auto = php_value::PhpArray::new();
    auto.insert("auto", Value::from("compress"));
    (
        demo(),
        options(Layout::Constrained, &[("imgix", Value::Array(auto))]),
        snapshot!("testRenderedUrls", "an imgix-specific operation"),
        snapshot!("testRenderedPictureUrls", "an imgix-specific operation"),
    )
}

#[rstest]
#[case::constrained_layout_both_dimensions(constrained_layout_both_dimensions())]
#[case::full_width_layout_both_dimensions(full_width_layout_both_dimensions())]
#[case::an_imgix_specific_operation(an_imgix_specific_operation())]
fn testRenderedUrls(#[case] data: Data) {
    let (provider, options, snapshot, _) = data;
    RendererSnapshotTestCase::test_rendered_urls(provider, &options, snapshot);
}

#[rstest]
#[case::constrained_layout_both_dimensions(constrained_layout_both_dimensions())]
#[case::full_width_layout_both_dimensions(full_width_layout_both_dimensions())]
#[case::an_imgix_specific_operation(an_imgix_specific_operation())]
fn testRenderedPictureUrls(#[case] data: Data) {
    let (provider, options, _, snapshot) = data;
    RendererSnapshotTestCase::test_rendered_picture_urls(provider, &options, snapshot);
}
