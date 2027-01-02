//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod cursor_codec_test;
mod cursor_pagination_builder_test;
mod cursor_pagination_test;
mod cursor_value_object_test;
mod named_functions_test;
mod navigation_test;
mod page_link_test;
mod pagination_builder_test;
mod pagination_info_formatter_test;
mod pagination_test;
mod pagination_url_generator_test;
mod paginator_interface_test;
mod paginator_test;
mod support;
#[cfg(all(feature = "live-component", feature = "doctrine-orm"))]
mod test_kernel;
mod translation_files_test;
mod twig;
mod ux_pagination_bundle_test;

/// The template sets of build.rs.
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}

/// tests/DependencyInjection.
mod dependency_injection {
    mod configuration_test;
    mod cursor_secret_lifecycle_test;
    pub mod support;
    mod ux_pagination_bundle_asset_mapper_test;
    mod ux_pagination_extension_test;
}

/// tests/Adapter.
mod adapter {
    mod array_cursor_invariant_test;
    mod array_pagination_adapter_test;
    mod callable_pagination_adapter_test;
    mod cursor_values_trait_test;
    #[cfg(feature = "doctrine-dbal")]
    pub mod dbal_support;
    #[cfg(feature = "doctrine-orm")]
    mod doctrine_cursor_invariant_test;
    #[cfg(feature = "doctrine-dbal")]
    mod doctrine_dbal_adapter_test;
    #[cfg(feature = "doctrine-dbal")]
    mod doctrine_dbal_cursor_invariant_test;
    #[cfg(feature = "doctrine-orm")]
    mod doctrine_orm_adapter_test;
    #[cfg(feature = "doctrine-orm")]
    pub mod orm_support;
}

/// tests/LiveComponent.
#[cfg(feature = "live-component")]
mod live_component {
    mod component_with_pagination_trait_test;
}

/// tests/Integration.
#[cfg(all(feature = "live-component", feature = "doctrine-orm"))]
mod integration {
    pub mod kernel_fixtures;
    pub mod kernel_services;
    mod ux_pagination_integration_test;
}

/// tests/Exception.
mod exception {
    mod exception_interface_test;
    mod exception_value_test;
    mod out_of_range_page_exception_test;
}

/// tests/Test.
mod test {
    mod paginator_factory_test;
}
