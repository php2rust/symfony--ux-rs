//! Port of `Symfony\UX\Icons\Registry\ChainIconRegistry` (internal).
//!
//! Upstream: symfony/ux-icons src/Registry/ChainIconRegistry.php

use std::fmt;

use crate::exception::{Error, IconNotFoundException};
use crate::icon::Icon;
use crate::icon_registry_interface::IconRegistryInterface;

/// One pass over the registries a container gives: each is created when
/// the pass reaches it, as PHP's generator creates it.
pub type RegistryIter = Box<dyn Iterator<Item = Result<Box<dyn IconRegistryInterface>, Error>>>;

/// The registries a container gives, read again on each `get()` (PHP
/// iterates the `iterable` each time).
pub type RegistryIterable = Box<dyn Fn() -> RegistryIter + Send + Sync>;

/// `iterable $registries`: a list, or an iterable read on each `get()`.
enum Registries {
    List(Vec<Box<dyn IconRegistryInterface>>),
    Iterable(RegistryIterable),
}

/// `ChainIconRegistry`: the first registry that has the icon.
pub struct ChainIconRegistry {
    registries: Registries,
}

impl fmt::Debug for ChainIconRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChainIconRegistry")
            .field(
                "registries",
                &match &self.registries {
                    Registries::List(list) => list.len().to_string(),
                    Registries::Iterable(_) => "iterable".to_owned(),
                },
            )
            .finish()
    }
}

impl ChainIconRegistry {
    /// `new ChainIconRegistry($registries)`.
    #[must_use]
    pub fn new(registries: Vec<Box<dyn IconRegistryInterface>>) -> Self {
        Self {
            registries: Registries::List(registries),
        }
    }

    /// `new ChainIconRegistry($registries)` with a lazy iterable (a
    /// container's `tagged_iterator`).
    #[must_use]
    pub fn from_iterable(registries: RegistryIterable) -> Self {
        Self {
            registries: Registries::Iterable(registries),
        }
    }
}

impl IconRegistryInterface for ChainIconRegistry {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        let mut not_found = None;
        match &self.registries {
            Registries::List(list) => {
                for registry in list {
                    match registry.get(name) {
                        Ok(icon) => return Ok(icon),
                        Err(Error::IconNotFound(e)) => not_found = Some(e),
                        Err(other) => return Err(other),
                    }
                }
            }
            Registries::Iterable(iterable) => {
                for registry in iterable() {
                    match registry?.get(name) {
                        Ok(icon) => return Ok(icon),
                        Err(Error::IconNotFound(e)) => not_found = Some(e),
                        Err(other) => return Err(other),
                    }
                }
            }
        }

        let mut message = format!("Icon \"{name}\" not found.");
        if let Some(e) = &not_found {
            message.push(' ');
            message.push_str(e.message());
        }

        Err(IconNotFoundException::with_previous(message, not_found.map(Error::from)).into())
    }
}
