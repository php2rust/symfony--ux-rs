//! Upstream: symfony/ux-keycdn-image tests/KeyCdnRendererSnapshotTest.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use rstest::rstest;
use symfony_ux_image::Layout;
use symfony_ux_image::provider::SharedProvider;
use symfony_ux_image::renderer::{RenderOptions, RenderOptionsArgs};
use symfony_ux_image::test::RendererSnapshotTestCase;
use symfony_ux_keycdn_image::KeyCdnProvider;

/// The snapshot `KeyCdnRendererSnapshotTest__<test> with data set
/// <name>__1.txt`.
macro_rules! snapshot {
    ($test:literal, $name:literal) => {
        include_str!(concat!(
            "data/snapshots/KeyCdnRendererSnapshotTest__",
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

fn options(layout: Layout) -> RenderOptions {
    RenderOptions::new(RenderOptionsArgs {
        layout,
        width: Some(800),
        height: Some(450),
        ..RenderOptionsArgs::default()
    })
    .unwrap()
}

fn demo() -> SharedProvider {
    Arc::new(KeyCdnProvider::new("zone.kxcdn.com", None))
}

fn constrained_layout_both_dimensions() -> Data {
    (
        demo(),
        options(Layout::Constrained),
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
        options(Layout::FullWidth),
        snapshot!("testRenderedUrls", "full-width layout, both dimensions"),
        snapshot!(
            "testRenderedPictureUrls",
            "full-width layout, both dimensions"
        ),
    )
}

fn fixed_layout_the_picture_sources_at_their_most_readable() -> Data {
    let options = RenderOptions::new(RenderOptionsArgs {
        layout: Layout::Fixed,
        width: Some(400),
        ..RenderOptionsArgs::default()
    })
    .unwrap();
    (
        demo(),
        options,
        snapshot!(
            "testRenderedUrls",
            "fixed layout, the picture sources at their most readable"
        ),
        snapshot!(
            "testRenderedPictureUrls",
            "fixed layout, the picture sources at their most readable"
        ),
    )
}

#[rstest]
#[case::constrained_layout_both_dimensions(constrained_layout_both_dimensions())]
#[case::full_width_layout_both_dimensions(full_width_layout_both_dimensions())]
#[case::fixed_layout_the_picture_sources_at_their_most_readable(
    fixed_layout_the_picture_sources_at_their_most_readable()
)]
fn testRenderedUrls(#[case] data: Data) {
    let (provider, options, snapshot, _) = data;
    RendererSnapshotTestCase::test_rendered_urls(provider, &options, snapshot);
}

#[rstest]
#[case::constrained_layout_both_dimensions(constrained_layout_both_dimensions())]
#[case::full_width_layout_both_dimensions(full_width_layout_both_dimensions())]
#[case::fixed_layout_the_picture_sources_at_their_most_readable(
    fixed_layout_the_picture_sources_at_their_most_readable()
)]
fn testRenderedPictureUrls(#[case] data: Data) {
    let (provider, options, _, snapshot) = data;
    RendererSnapshotTestCase::test_rendered_picture_urls(provider, &options, snapshot);
}
