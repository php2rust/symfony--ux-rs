//! zenstruck/foundry in the tests: the `Factories` and `ResetDatabase`
//! traits ([`FoundryTest`]).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "Foundry's configuration closure and the test share the test case (Rc)"
)]

use std::ops::Deref;
use std::rc::Rc;

use foundry::test::factories::{boot_foundry, shutdown_foundry};
use foundry::test::reset_database::{
    BootedKernel, reset_database_before_each_test, reset_database_before_first_test,
};
use php_value::{Thrown, Value};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Error as DiError;
use symfony_framework_bundle::test::kernel_test_case::{KernelTestCase, KernelTestCaseHooks};
use symfony_framework_bundle::test::test_container::TestContainer;

use crate::fixtures::entity;
use crate::test_kernel::{Hooks, kernel_test_case};

/// `Zenstruck\Foundry\Configuration`'s service.
const CONFIGURATION: &str = ".zenstruck_foundry.configuration";

/// A thrown error as a test failure.
pub fn fail(e: &Thrown) -> String {
    format!("{}: {}", e.class, e.message.to_string_lossy())
}

/// `getContainer()->get('.zenstruck_foundry.configuration')`, `None`
/// when the container has no such service.
fn configuration_service<H>(case: &KernelTestCase<H>) -> Result<Option<Value>, Thrown>
where
    H: KernelTestCaseHooks,
{
    let to_thrown = |e: DiError| Thrown::new(e.class(), e.message(), e.code());
    let container = case.get_container().map_err(to_thrown)?;
    let container = TestContainer::from_value(&container)
        .ok_or_else(|| Thrown::new("TypeError", "test.service_container", 0))?;
    if !container.has(CONFIGURATION).map_err(to_thrown)? {
        return Ok(None);
    }
    container
        .get(CONFIGURATION, InvalidBehavior::Exception)
        .map_err(to_thrown)
}

/// The kernel `getContainer()` boots, with its configuration service.
fn booted_kernel<H>(case: &KernelTestCase<H>) -> Result<BootedKernel, Thrown>
where
    H: KernelTestCaseHooks,
{
    let configuration = configuration_service(case)?;
    let kernel = case
        .kernel()
        .ok_or_else(|| Thrown::new("LogicException", "The kernel is not booted.", 0))?;
    Ok((kernel, configuration))
}

/// A test case that uses `Factories` and `ResetDatabase`: the database
/// is reset (`#[BeforeClass]` and `#[Before]`) when it is made, Foundry
/// is booted for the test case's container, and dropping it shuts
/// Foundry down (`#[After]`).
pub struct FoundryTest;

impl FoundryTest {
    /// The hooks of the test class `class`, for the `KernelTestCase`
    /// `case`. The caller holds
    /// [`one_at_a_time`](crate::test_kernel::one_at_a_time).
    pub fn new(class: &'static str, case: &Rc<KernelTestCase<Hooks>>) -> Self {
        Self::reset_database(class);
        let case = Rc::clone(case);
        boot_foundry(move || configuration_service(&case));
        Self
    }

    /// The hooks of the test class `class`, for the `WebTestCase` (or
    /// other wrapper of a `KernelTestCase`) `case`.
    pub fn web<T>(class: &'static str, case: &Rc<T>) -> Self
    where
        T: Deref<Target = KernelTestCase<Hooks>> + 'static,
    {
        Self::reset_database(class);
        let case = Rc::clone(case);
        boot_foundry(move || configuration_service(&case));
        Self
    }

    /// `ResetDatabase`: before the first test and before each test.
    fn reset_database(class: &'static str) {
        entity::declare();
        let reset = kernel_test_case(class);
        reset_database_before_first_test(
            || booted_kernel(&reset),
            || {
                reset
                    .ensure_kernel_shutdown()
                    .expect("ensureKernelShutdown()");
            },
        )
        .unwrap_or_else(|e| panic!("{}", fail(&e)));
        let reset = kernel_test_case(class);
        reset_database_before_each_test(
            || booted_kernel(&reset),
            || {
                reset
                    .ensure_kernel_shutdown()
                    .expect("ensureKernelShutdown()");
            },
        )
        .unwrap_or_else(|e| panic!("{}", fail(&e)));
    }
}

impl Drop for FoundryTest {
    fn drop(&mut self) {
        shutdown_foundry();
    }
}
