//! Port of `Symfony\UX\LiveComponent\Test\InteractsWithLiveComponents`.
//!
//! `createLiveComponent()` and the event assertions, for a
//! `KernelTestCase` (the trait's `instanceof KernelTestCase` check is the
//! type of its implementation here).
//!
//! Upstream: symfony/ux-live-component src/Test/InteractsWithLiveComponents.php

use std::error::Error as StdError;
use std::fmt;

use php_value::{Handle, PhpArray, PhpString, Thrown, Value};
use symfony_dependency_injection::Error as DiError;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::kernel_browser::KernelBrowser;
use symfony_framework_bundle::test::{KernelTestCase, KernelTestCaseHooks, SharedClient};
use symfony_ux_twig_component::dependency_injection::service_objects::component_factory_of;

use super::test_live_component::{TestLiveComponent, twig_thrown};
use super::util::AssertionFailedError;
use super::util::assert_dispatched_event::AssertDispatchedEvent;
use super::util::assert_emitted_event::AssertEmittedEvent;
use crate::dependency_injection::service_objects::{hydrator_of, metadata_factory_of};

/// What a test helper fails with: a PHP exception, or a failed
/// assertion.
#[derive(Debug, Clone)]
pub enum Error {
    /// What the component, the kernel or a request threw.
    Thrown(Thrown),
    /// PHPUnit's `AssertionFailedError`.
    AssertionFailed(AssertionFailedError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Thrown(thrown) => write!(f, "{}: {}", thrown.class, thrown.message),
            Self::AssertionFailed(error) => error.fmt(f),
        }
    }
}

impl StdError for Error {}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::Thrown(thrown)
    }
}

impl From<AssertionFailedError> for Error {
    fn from(error: AssertionFailedError) -> Self {
        Self::AssertionFailed(error)
    }
}

fn di_thrown(error: &DiError) -> Thrown {
    Thrown::new(error.class(), PhpString::from(error.message()), 0)
}

/// `assertNotNull($event, $message)` / `assertNull($event, $message)`.
fn failed(message: &str, expected_null: bool) -> AssertionFailedError {
    let assertion = if expected_null {
        "Failed asserting that an array is null."
    } else {
        "Failed asserting that null is not null."
    };
    AssertionFailedError::new(format!("{message}\n{assertion}"))
}

/// `trait InteractsWithLiveComponents`.
pub trait InteractsWithLiveComponents {
    /// `self::getContainer()->get($id)`.
    ///
    /// # Errors
    ///
    /// What the container throws.
    fn service(&self, id: &str) -> Result<Value, Thrown>;

    /// `self::getContainer()->get('test.client')`: a new client of the
    /// booted kernel.
    ///
    /// # Errors
    ///
    /// What booting the kernel throws.
    fn test_client(&self) -> Result<SharedClient, Thrown>;

    /// `createLiveComponent($name, $data, $client)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` for a component that is not live, and what the
    /// factory throws for an unknown one.
    fn create_live_component(
        &self,
        name: &str,
        data: PhpArray,
        client: Option<SharedClient>,
    ) -> Result<TestLiveComponent, Thrown> {
        let factory = component_factory_of(&self.service("ux.twig_component.component_factory")?)
            .map_err(|e| twig_thrown(&e))?;
        let metadata = factory
            .metadata_for(name.as_bytes())
            .map_err(|e| twig_thrown(&e))?;

        if !metadata.get("live", Value::Null).is_truthy() {
            return Err(Thrown::new(
                "LogicException",
                format!("The \"{name}\" component is not a live component."),
                0,
            ));
        }

        let client = match client {
            Some(client) => client,
            None => self.test_client()?,
        };
        let hydrator = hydrator_of(&self.service("ux.live_component.component_hydrator")?)
            .map_err(|e| twig_thrown(&e))?;
        let metadata_factory =
            metadata_factory_of(&self.service("ux.live_component.metadata_factory")?)
                .map_err(|e| twig_thrown(&e))?;
        TestLiveComponent::new(
            metadata,
            data,
            factory,
            client,
            hydrator,
            metadata_factory,
            self.service("router")?,
        )
    }

    /// `assertComponentEmitEvent($testLiveComponent, $expectedEventName)`.
    ///
    /// # Errors
    ///
    /// An event the component did not emit, and what rendering throws.
    fn assert_component_emit_event(
        &self,
        test_live_component: &mut TestLiveComponent,
        expected_event_name: &str,
    ) -> Result<AssertEmittedEvent, Error> {
        let render = test_live_component.render()?;
        let Some(event) = TestLiveComponent::get_emitted_event(&render, expected_event_name)?
        else {
            return Err(failed(
                &format!(
                    "The component \"{}\" did not emit event \"{expected_event_name}\".",
                    test_live_component.get_name()
                ),
                false,
            )
            .into());
        };
        Ok(AssertEmittedEvent::new(
            &text(event.get(&"event".into())),
            array(event.get(&"data".into())),
        ))
    }

    /// `assertComponentNotEmitEvent($testLiveComponent, $eventName)`.
    ///
    /// # Errors
    ///
    /// An event the component emitted, and what rendering throws.
    fn assert_component_not_emit_event(
        &self,
        test_live_component: &mut TestLiveComponent,
        event_name: &str,
    ) -> Result<(), Error> {
        let render = test_live_component.render()?;
        if TestLiveComponent::get_emitted_event(&render, event_name)?.is_some() {
            return Err(failed(
                &format!(
                    "The component \"{}\" did emit event \"{event_name}\".",
                    test_live_component.get_name()
                ),
                true,
            )
            .into());
        }
        Ok(())
    }

    /// `assertComponentDispatchBrowserEvent($testLiveComponent,
    /// $expectedEventName)`.
    ///
    /// # Errors
    ///
    /// A browser event the component did not dispatch, and what
    /// rendering throws.
    fn assert_component_dispatch_browser_event(
        &self,
        test_live_component: &mut TestLiveComponent,
        expected_event_name: &str,
    ) -> Result<AssertDispatchedEvent, Error> {
        let render = test_live_component.render()?;
        let Some(event) =
            TestLiveComponent::get_dispatched_browser_event(&render, expected_event_name)?
        else {
            return Err(failed(
                &format!(
                    "The component \"{}\" did no dispatch browser event \"{expected_event_name}\".",
                    test_live_component.get_name()
                ),
                false,
            )
            .into());
        };
        Ok(AssertDispatchedEvent::new(
            &text(event.get(&"event".into())),
            array(event.get(&"payload".into())),
        ))
    }

    /// `assertComponentNotDispatchBrowserEvent($testLiveComponent,
    /// $eventName)`.
    ///
    /// # Errors
    ///
    /// A browser event the component dispatched, and what rendering
    /// throws.
    fn assert_component_not_dispatch_browser_event(
        &self,
        test_live_component: &mut TestLiveComponent,
        event_name: &str,
    ) -> Result<(), Error> {
        let render = test_live_component.render()?;
        if TestLiveComponent::get_dispatched_browser_event(&render, event_name)?.is_some() {
            return Err(failed(
                &format!(
                    "The component \"{}\" did dispatch browser event \"{event_name}\".",
                    test_live_component.get_name()
                ),
                true,
            )
            .into());
        }
        Ok(())
    }
}

fn text(value: Option<&Value>) -> String {
    value
        .and_then(Value::to_php_string)
        .map_or_default(|text| text.to_string_lossy().into_owned())
}

fn array(value: Option<&Value>) -> PhpArray {
    match value {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    }
}

impl<H: KernelTestCaseHooks> InteractsWithLiveComponents for KernelTestCase<H> {
    fn service(&self, id: &str) -> Result<Value, Thrown> {
        self.with_test_container(|container| container.get(id, InvalidBehavior::Exception))
            .map_err(|e| di_thrown(&e))
            .map(Option::unwrap_or_default)
    }

    fn test_client(&self) -> Result<SharedClient, Thrown> {
        let kernel = self.service("kernel")?;
        let class = kernel.as_object().map_or_else(
            || self.class().unwrap_or_default(),
            |k| k.class().to_owned(),
        );
        let kernel = self
            .kernel()
            .ok_or_else(|| Thrown::new("LogicException", "The kernel is not booted.", 0))?;
        Ok(Handle::new(KernelBrowser::browser(
            &class,
            kernel,
            &PhpArray::new(),
            None,
            None,
        )))
    }
}
