//! The tests, built as one binary: each `tests/*.rs` file is a module;
//! the shared helpers are in `support.rs`.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod circle_test;
mod cluster_test;
mod clustering_performance_test;
mod component_with_map_recorded;
mod coordinate_utils_test;
mod distance_calculator_test;
mod distance_unit_test;
mod dsn_test;
mod dummy_options;
mod elements_test;
mod grid_clustering_algorithm_test;
mod icon_test;
mod info_window_test;
mod kernel_recorded;
mod map_factory_test;
mod map_options_normalizer_test;
mod map_test;
mod marker_test;
mod morton_clustering_algorithm_test;
mod named_functions_test;
mod null_renderer_factory_test;
mod null_renderer_test;
mod point_test;
mod polygon_test;
mod rectangle_test;
mod renderer_double;
mod renderer_test;
mod renderers_test;
mod support;
mod test_kernel;
mod twig_test;
mod ux_map_bundle_asset_mapper_test;
mod ux_map_bundle_test;

/// The tests' templates (twig/map_*_test.rs).
mod twig {
    mod map_component_test;
    mod map_extension_test;
}

/// The strings the tests give `createTemplate()`, compiled by the build
/// script.
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/kernel_templates.rs"));
}
