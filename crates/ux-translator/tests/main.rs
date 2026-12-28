//! Tests of symfony/ux-translator, in one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod entity_translations;
mod functional_test;
mod intl_message_parser_test;
mod kernel_recorded;
mod message_parameters_test;
mod test_kernel;
mod translations_cache_warmer_test;
mod translations_dumper_test;
mod ux_translator_bundle_test;
mod ux_translator_extension_asset_mapper_test;
mod warm_cache_command_test;
