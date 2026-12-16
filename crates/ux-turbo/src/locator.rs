//! A service locator of one kind of service: what the
//! `ServiceProviderInterface` arguments of the ported classes give
//! (`tagged_locator()` in the container, `ServiceLocatorTrait` in the
//! tests).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "located services are shared, as the container shares them"
)]

use std::fmt;
use std::rc::Rc;

use crate::error::Result;

/// A factory of a located service.
pub type Factory<T> = Rc<dyn Fn() -> Result<Rc<T>>>;

/// `ServiceProviderInterface` of services of type `T`.
pub struct Locator<T: ?Sized> {
    factories: Vec<(String, Factory<T>)>,
}

impl<T: ?Sized> Clone for Locator<T> {
    fn clone(&self) -> Self {
        Self {
            factories: self.factories.clone(),
        }
    }
}

impl<T: ?Sized> fmt::Debug for Locator<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.factories.iter().map(|(id, _)| id))
            .finish()
    }
}

impl<T: ?Sized> Default for Locator<T> {
    fn default() -> Self {
        Self {
            factories: Vec::new(),
        }
    }
}

impl<T: ?Sized> Locator<T> {
    /// `new class($factories) implements ServiceProviderInterface { use
    /// ServiceLocatorTrait; }`.
    #[must_use]
    pub fn new(factories: Vec<(String, Factory<T>)>) -> Self {
        Self { factories }
    }

    /// A locator of services already made.
    #[must_use]
    pub fn of(services: Vec<(String, Rc<T>)>) -> Self
    where
        T: 'static,
    {
        Self::new(
            services
                .into_iter()
                .map(|(id, service)| {
                    let factory: Factory<T> = Rc::new(move || Ok(Rc::clone(&service)));
                    (id, factory)
                })
                .collect(),
        )
    }

    /// `has($id)`.
    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        self.factories.iter().any(|(i, _)| i == id)
    }

    /// `get($id)`: `None` when the locator has no such service, else the
    /// service or what making it threw.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<Result<Rc<T>>> {
        self.factories
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, factory)| factory())
    }

    /// `getProvidedServices()`'s keys.
    #[must_use]
    pub fn ids(&self) -> Vec<&str> {
        self.factories.iter().map(|(id, _)| id.as_str()).collect()
    }
}
