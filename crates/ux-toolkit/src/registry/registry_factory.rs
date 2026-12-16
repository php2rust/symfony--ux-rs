//! `RegistryFactory`: the registry of a kit name.
//!
//! Upstream: symfony/ux-toolkit src/Registry/RegistryFactory.php

use std::fmt;

use crate::exception::{Error, Result};
use crate::regex;
use crate::registry::{LocalRegistry, RE_GITHUB_KIT, RegistryInterface, Type};

/// `final class RegistryFactory`.
pub struct RegistryFactory {
    /// The `$registries` service locator, keyed by [`Type::value`].
    registries: Vec<(Type, Box<dyn RegistryInterface>)>,
}

impl fmt::Debug for RegistryFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegistryFactory")
            .field("registries", &self.registries)
            .finish()
    }
}

impl RegistryFactory {
    /// `new RegistryFactory($registries)`.
    pub fn new(registries: Vec<(Type, Box<dyn RegistryInterface>)>) -> Self {
        Self { registries }
    }

    /// `getForKit($kit)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for a kit name no registry supports,
    /// a `\LogicException` when that registry is not registered.
    pub fn get_for_kit(&self, kit: &str) -> Result<&dyn RegistryInterface> {
        let r#type = if regex::is_match(RE_GITHUB_KIT, kit) {
            Type::GitHub
        } else if LocalRegistry::supports(kit) {
            Type::Local
        } else {
            return Err(Error::invalid_argument(format!(
                "The kit \"{kit}\" is not valid."
            )));
        };

        self.registries
            .iter()
            .find(|(t, _)| *t == r#type)
            .map(|(_, registry)| registry.as_ref())
            .ok_or_else(|| {
                Error::logic(format!(
                    "The registry for the kit \"{kit}\" is not registered."
                ))
            })
    }
}
