//! `LiveComponentHydratorTest`'s provider tests on the booted test kernel,
//! built as their own binary: every kernel test keeps memory until its
//! binary exits, and these 61 kernel boots do not fit in one binary with
//! the other tests.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    non_snake_case,
    reason = "test code; test names are PHPUnit's"
)]
#![expect(
    dead_code,
    reason = "the kernel's modules are shared with tests/main.rs, which uses all of them"
)]

mod download_components;
mod fixture_enums;
mod fixture_normalizers;
mod form_components;
mod foundry;
mod hydration_provider_test;
mod kernel_components;
mod kernel_services;
mod live_fixtures;
mod many_fields_form;
mod test_kernel;
mod testing_deterministic_id_twig_extension;
mod url_bound_props;
mod validating_component;

/// `TestingDeterministicIdTwigExtension::getIdForTest()`, which the
/// compiled fixture templates call by this path.
mod deterministic_twig_id_calculator_test {
    use php_value::Value;
    use symfony_ux_live_component::twig::deterministic_twig_id_calculator::DeterministicTwigIdCalculator;
    use twig::runtime::{Call, R};

    thread_local! {
        static CALCULATOR: DeterministicTwigIdCalculator = DeterministicTwigIdCalculator::default();
    }

    /// `getIdForTest()`.
    pub fn get_id_for_test(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
        let id = CALCULATOR.with(|calculator| calculator.calculate_deterministic_id(true, None))?;
        Ok(Value::from(id.as_str()))
    }
}

/// The fixture templates, compiled by the build script.
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}
