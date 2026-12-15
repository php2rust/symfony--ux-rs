//! A `KernelTestCase` on `Kernel`, as the kernel tests use it.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::sync::{Arc, MutexGuard};

use php_value::{PhpArray, Value};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::test::{KernelTestCase, TestContainer, TestKernel};
use symfony_twig_bridge::service::EnvironmentObject;

use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

/// The test case. Dropping it is the test's `tearDown()`.
pub struct Case {
    case: KernelTestCase<Hooks>,
    _one: MutexGuard<'static, ()>,
}

impl Case {
    /// The test case of the test class `class`, not booted.
    pub fn new(class: &'static str) -> Self {
        let one = one_at_a_time();
        Self {
            case: kernel_test_case(class),
            _one: one,
        }
    }

    /// `self::bootKernel()`.
    pub fn boot(&self) -> TestKernel {
        self.case.boot_kernel(&PhpArray::new()).expect("bootKernel")
    }

    /// `self::getContainer()->get($id)`, which boots the kernel.
    pub fn get(&self, id: &str) -> Value {
        let container = self.case.get_container().expect("getContainer");
        TestContainer::from_value(&container)
            .expect("test container")
            .get(id, InvalidBehavior::Exception)
            .expect(id)
            .expect(id)
    }

    /// The `twig` service.
    pub fn twig(&self) -> Arc<EnvironmentObject> {
        EnvironmentObject::of(&self.get("twig")).expect("twig")
    }
}
