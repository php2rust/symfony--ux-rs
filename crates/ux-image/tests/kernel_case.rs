//! A `KernelTestCase` on `TestKernel`, as the kernel tests use it.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::result::Result as StdResult;
use std::sync::{Arc, MutexGuard};

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result;
use symfony_dotenv::Globals;
use symfony_framework_bundle::test::{KernelTestCase, TestContainer};
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_image::ImageUrlGenerator;
use symfony_ux_image::dependency_injection::service_objects::{
    ImageUrlGeneratorObject, ProviderObject,
};
use symfony_ux_image::provider::SharedProvider;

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

    /// `$_ENV`, `$_SERVER` and `putenv()`.
    pub fn globals(&self) -> MutexGuard<'_, Globals> {
        self.case.globals()
    }

    /// `self::bootKernel(['environment' => $environment])`.
    pub fn boot(&self, environment: &str) -> Result<()> {
        let options = if environment == "test" {
            PhpArray::new()
        } else {
            php_array!["environment" => environment]
        };
        self.case.boot_kernel(&options).map(drop)
    }

    /// A test case booted in `environment`.
    pub fn booted(class: &'static str, environment: &str) -> Self {
        let case = Self::new(class);
        case.boot(environment).expect("bootKernel");
        case
    }

    /// `self::getContainer()->get($id)`.
    pub fn get(&self, id: &str) -> Value {
        let container = self.case.get_container().expect("getContainer");
        TestContainer::from_value(&container)
            .expect("test container")
            .get(id, InvalidBehavior::Exception)
            .expect(id)
            .expect(id)
    }

    /// `self::getContainer()->has($id)`.
    pub fn has(&self, id: &str) -> bool {
        let container = self.case.get_container().expect("getContainer");
        TestContainer::from_value(&container)
            .expect("test container")
            .has(id)
            .expect(id)
    }

    /// The `ux_image.provider` service.
    pub fn provider(&self) -> SharedProvider {
        ProviderObject::of(&self.get("ux_image.provider")).expect("a provider")
    }

    /// The `test.ux_image.url_generator` service.
    pub fn url_generator(&self) -> Arc<ImageUrlGenerator> {
        ImageUrlGeneratorObject::of(&self.get("test.ux_image.url_generator"))
            .expect("an ImageUrlGenerator")
    }

    /// The `twig` service.
    pub fn twig(&self) -> Arc<EnvironmentObject> {
        EnvironmentObject::of(&self.get("twig")).expect("twig")
    }

    /// `$twig->createTemplate($source)->render($context)`.
    pub fn render(&self, source: &str, context: PhpArray) -> StdResult<String, twig::Error> {
        let output = self
            .twig()
            .create_template(source.as_bytes(), None)?
            .render(context)?;
        Ok(String::from_utf8(output).expect("UTF-8"))
    }
}

/// `catch (RuntimeError $e)`: `$e->getPrevious()`, which must be an
/// `InvalidArgumentException`.
pub fn previous_invalid_argument(error: &twig::Error) -> String {
    assert_eq!("Twig\\Error\\RuntimeError", error.class(), "{error}");
    let previous = error.previous().expect("a previous exception");
    assert_eq!(
        "Symfony\\UX\\Image\\Exception\\InvalidArgumentException",
        previous.class()
    );
    String::from_utf8_lossy(previous.message()).into_owned()
}
