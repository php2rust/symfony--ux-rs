//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod image_presets_test;
mod image_transformation_test;
mod image_url_generator_test;
mod kernel_case;
mod named_functions_test;
mod support;
mod test_kernel;
mod ux_image_bundle_test;

/// tests/Fixtures.
mod fixtures {
    pub mod fake_provider;
    pub mod fake_provider_factory;
}

/// tests/DependencyInjection.
mod dependency_injection {
    mod ux_image_extension_test;
}

/// tests/Exception.
mod exception {
    mod unsupported_scheme_exception_test;
}

/// tests/Provider.
mod provider {
    mod abstract_provider_factory_test;
    mod dsn_test;
    mod null_provider_test;
    mod path_encoder_test;
    mod provider_resolver_test;
}

/// tests/Renderer.
mod renderer {
    mod image_renderer_test;
    mod layout_resolver_test;
    mod render_options_test;
}

/// tests/Integration.
mod integration {
    mod bundle_initialization_test;
}

/// tests/Twig.
mod twig {
    mod image_component_test;
    mod image_runtime_test;
    mod render_options_factory_test;
}

/// The compiled templates of `TestKernel` (`build.rs`).
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/kernel_templates.rs"));
}
