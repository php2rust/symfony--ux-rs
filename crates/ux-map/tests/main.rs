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
mod coordinate_utils_test;
mod distance_calculator_test;
mod distance_unit_test;
mod dsn_test;
mod dummy_options;
mod grid_clustering_algorithm_test;
mod icon_test;
mod info_window_test;
mod map_factory_test;
mod map_options_normalizer_test;
mod map_test;
mod marker_test;
mod morton_clustering_algorithm_test;
mod null_renderer_factory_test;
mod null_renderer_test;
mod point_test;
mod polygon_test;
mod rectangle_test;
mod renderer_test;
mod renderers_test;
mod support;
