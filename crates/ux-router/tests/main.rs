//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod fixture_routes;
mod functional_test;
mod javascript_regex_converter_test;
mod kernel_recorded;
mod refresh_routes_listener_test;
mod route_filter_test;
mod route_loaders;
mod route_normalizer_test;
mod routes_cache_warmer_test;
mod routes_dumper_test;
mod test_kernel;
mod type_script_route_printer_test;
mod url_generator_parity_test;
mod ux_router_bundle_asset_mapper_test;
mod ux_router_bundle_test;
mod warm_cache_command_test;
