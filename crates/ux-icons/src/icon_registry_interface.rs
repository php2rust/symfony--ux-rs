//! Port of `Symfony\UX\Icons\IconRegistryInterface`.
//!
//! Upstream: symfony/ux-icons src/IconRegistryInterface.php

use crate::exception::Error;
use crate::icon::Icon;

/// `IconRegistryInterface`.
pub trait IconRegistryInterface: Send + Sync {
    /// `get($name)`.
    ///
    /// # Errors
    ///
    /// `IconNotFoundException` when the registry has no such icon, and
    /// what reading the icon throws.
    fn get(&self, name: &str) -> Result<Icon, Error>;
}

impl<T: IconRegistryInterface + ?Sized> IconRegistryInterface for &T {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        (**self).get(name)
    }
}
