//! The services that upstream's subscribers read from their service
//! locators (`ServiceSubscriberInterface::getSubscribedServices()`).
//!
//! An event subscriber is shared by the dispatcher (`Send + Sync`), but
//! the services it reads render with Twig, so they are bound to the
//! thread that handles the request: a [`LiveServiceLocator`] gives them
//! for the calling thread. Each method's default is the container's
//! `ServiceNotFoundException`.
//!
//! Upstream: none
#![expect(
    clippy::disallowed_types,
    reason = "the services are shared with the other services of their thread (Rc), or by every thread (Arc), as PHP shares objects"
)]

use std::rc::Rc;
use std::sync::Arc;

use symfony_ux_twig_component::component_factory::ComponentFactory;
use twig::Error;

use crate::live_component_hydrator::LiveComponentHydrator;
use crate::metadata::live_component_metadata_factory::LiveComponentMetadataFactory;
use crate::twig::deterministic_twig_id_calculator::DeterministicTwigIdCalculator;
use crate::util::child_component_partial_renderer::ChildComponentPartialRenderer;
use crate::util::live_controller_attributes_creator::LiveControllerAttributesCreator;
use crate::util::request_props_extractor::RequestPropsExtractor;

/// The container's error for a service the locator does not have.
fn not_found(id: &str) -> Error {
    Error::exception(
        "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
        format!("You have requested a non-existent service \"{id}\"."),
    )
}

/// The live services of the calling thread.
pub trait LiveServiceLocator: Send + Sync {
    /// `ComponentFactory` (symfony/ux-twig-component).
    ///
    /// # Errors
    ///
    /// When the locator does not have it.
    fn component_factory(&self) -> Result<ComponentFactory, Error> {
        Err(not_found("Symfony\\UX\\TwigComponent\\ComponentFactory"))
    }

    /// `LiveComponentMetadataFactory`.
    ///
    /// # Errors
    ///
    /// When the locator does not have it.
    fn metadata_factory(&self) -> Result<Rc<LiveComponentMetadataFactory>, Error> {
        Err(not_found(
            "Symfony\\UX\\LiveComponent\\Metadata\\LiveComponentMetadataFactory",
        ))
    }

    /// `LiveComponentHydrator`.
    ///
    /// # Errors
    ///
    /// When the locator does not have it.
    fn hydrator(&self) -> Result<Rc<LiveComponentHydrator>, Error> {
        Err(not_found(
            "Symfony\\UX\\LiveComponent\\LiveComponentHydrator",
        ))
    }

    /// `LiveControllerAttributesCreator`.
    ///
    /// # Errors
    ///
    /// When the locator does not have it.
    fn attributes_creator(&self) -> Result<Rc<LiveControllerAttributesCreator>, Error> {
        Err(not_found(
            "Symfony\\UX\\LiveComponent\\Util\\LiveControllerAttributesCreator",
        ))
    }

    /// `ChildComponentPartialRenderer`.
    ///
    /// # Errors
    ///
    /// When the locator does not have it.
    fn child_component_partial_renderer(&self) -> Result<Rc<ChildComponentPartialRenderer>, Error> {
        Err(not_found(
            "Symfony\\UX\\LiveComponent\\Util\\ChildComponentPartialRenderer",
        ))
    }

    /// `DeterministicTwigIdCalculator`, a service shared by every thread.
    ///
    /// # Errors
    ///
    /// When the locator does not have it.
    fn deterministic_id_calculator(&self) -> Result<Arc<DeterministicTwigIdCalculator>, Error> {
        Err(not_found(
            "Symfony\\UX\\LiveComponent\\Twig\\DeterministicTwigIdCalculator",
        ))
    }

    /// `RequestPropsExtractor`.
    ///
    /// # Errors
    ///
    /// When the locator does not have it.
    fn request_props_extractor(&self) -> Result<Rc<RequestPropsExtractor>, Error> {
        Err(not_found(
            "Symfony\\UX\\LiveComponent\\Util\\RequestPropsExtractor",
        ))
    }

    /// The `router` service (`RouterInterface`), as a PHP value.
    ///
    /// # Errors
    ///
    /// When the locator does not have it.
    fn router(&self) -> Result<php_value::Value, Error> {
        Err(not_found("Symfony\\Component\\Routing\\RouterInterface"))
    }
}
