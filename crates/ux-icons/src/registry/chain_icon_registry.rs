//! Port of `Symfony\UX\Icons\Registry\ChainIconRegistry` (internal).
//!
//! Upstream: symfony/ux-icons src/Registry/ChainIconRegistry.php

use std::fmt;

use crate::exception::{Error, IconNotFoundException};
use crate::icon::Icon;
use crate::icon_registry_interface::IconRegistryInterface;

/// `ChainIconRegistry`: the first registry that has the icon.
pub struct ChainIconRegistry {
    registries: Vec<Box<dyn IconRegistryInterface>>,
}

impl fmt::Debug for ChainIconRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChainIconRegistry")
            .field("registries", &self.registries.len())
            .finish()
    }
}

impl ChainIconRegistry {
    /// `new ChainIconRegistry($registries)`.
    #[must_use]
    pub fn new(registries: Vec<Box<dyn IconRegistryInterface>>) -> Self {
        Self { registries }
    }
}

impl IconRegistryInterface for ChainIconRegistry {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        let mut last = None;
        for registry in &self.registries {
            match registry.get(name) {
                Ok(icon) => return Ok(icon),
                Err(Error::IconNotFound(e)) => last = Some(e),
                Err(other) => return Err(other),
            }
        }

        let mut message = format!("Icon \"{name}\" not found.");
        if let Some(e) = &last {
            message.push(' ');
            message.push_str(e.message());
        }

        Err(IconNotFoundException::with_previous(message, last.map(Error::from)).into())
    }
}
