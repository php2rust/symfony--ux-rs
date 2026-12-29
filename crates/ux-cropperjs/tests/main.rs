//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod configuration_test;
mod crop_test;
mod cropper_type_test;
mod cropperjs_bundle_test;
mod cropperjs_extension_asset_mapper_test;
mod cropperjs_extension_test;
mod custom_driver_test;
mod images_recorded;
mod kernel_recorded;
mod test_kernel;

/// The templates, compiled by the build script.
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}
