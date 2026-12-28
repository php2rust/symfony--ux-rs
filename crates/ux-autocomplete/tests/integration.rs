//! tests/Integration: the helpers the test classes share.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the test case is shared as Rc, as PHPUnit shares the test case"
)]

use std::rc::Rc;

use php_value::Value;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::test::kernel_test_case::{KernelTestCase, TestKernel};
use symfony_framework_bundle::test::test_container::TestContainer;

use crate::foundry::FoundryTest;
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

mod autocomplete_results_executor_test;
mod doctrine;
mod form;
mod wiring_test;

/// `$kernel->getContainer()->get($id)`.
pub fn service(kernel: &TestKernel, id: &str) -> Value {
    kernel
        .get_container()
        .expect("getContainer()")
        .get(id, InvalidBehavior::Exception)
        .expect(id)
        .unwrap_or_else(|| panic!("no {id} service"))
}

/// `self::getContainer()->get($id)`.
pub fn test_service(case: &KernelTestCase<Hooks>, id: &str) -> Value {
    let container = case.get_container().expect("getContainer()");
    TestContainer::from_value(&container)
        .expect("a test container")
        .get(id, InvalidBehavior::Exception)
        .expect(id)
        .unwrap_or_else(|| panic!("no {id} service"))
}

/// Runs `test` of the test class `class` (`use Factories; use
/// ResetDatabase;`): the database reset and Foundry booted.
pub fn with_foundry(class: &'static str, test: impl FnOnce(&KernelTestCase<Hooks>)) {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(class));
    let foundry = FoundryTest::new(class, &case);
    test(&case);
    drop(foundry);
    case.ensure_kernel_shutdown()
        .expect("ensureKernelShutdown()");
}

/// Runs `test` of the test class `class` (a `KernelTestCase` without
/// Foundry).
pub fn with_kernel(class: &'static str, test: impl FnOnce(&KernelTestCase<Hooks>)) {
    let _one = one_at_a_time();
    let case = kernel_test_case(class);
    test(&case);
    case.ensure_kernel_shutdown()
        .expect("ensureKernelShutdown()");
}
