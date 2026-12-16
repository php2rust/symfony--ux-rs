//! Port of `Symfony\UX\Autocomplete\Doctrine\DoctrineRegistryWrapper`: the
//! `doctrine` manager registry, or a `LogicException` without Doctrine.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Doctrine/DoctrineRegistryWrapper.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry and the entity managers are shared services (Arc)"
)]

use std::fmt;
use std::sync::Arc;

use php_value::Thrown;
use php2rust_doctrine_orm::entity_manager_interface::{EntityManagerInterface, entity_manager_of};
use php2rust_doctrine_orm::entity_repository::EntityRepository;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager};

/// `DoctrineRegistryWrapper::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Doctrine\\DoctrineRegistryWrapper";

/// `class DoctrineRegistryWrapper`.
#[derive(Clone, Default)]
pub struct DoctrineRegistryWrapper {
    registry: Option<Arc<dyn ManagerRegistry>>,
}

impl fmt::Debug for DoctrineRegistryWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineRegistryWrapper")
            .field("registry", &self.registry.is_some())
            .finish()
    }
}

impl DoctrineRegistryWrapper {
    /// `new DoctrineRegistryWrapper($registry)`.
    #[must_use]
    pub fn new(registry: Option<Arc<dyn ManagerRegistry>>) -> Self {
        Self { registry }
    }

    /// `getRepository($class)`: the repository of the entity manager of
    /// the class (`AbstractManagerRegistry::selectManager()`: the default
    /// manager when no manager has the class).
    ///
    /// # Errors
    ///
    /// The `LogicException` without Doctrine, and what the registry
    /// throws.
    pub fn get_repository(&self, class: &str) -> Result<Arc<EntityRepository>, Thrown> {
        let registry = self.get_registry()?;
        let manager = match registry.get_manager_for_class(class)? {
            Some(manager) => manager,
            None => registry.get_manager(None)?,
        };
        entity_manager(manager)?.get_repository(class)
    }

    /// `getManagerForClass($class)`; `None` when no manager has the
    /// class.
    ///
    /// # Errors
    ///
    /// The `LogicException` without Doctrine, and what the registry
    /// throws.
    pub fn get_manager_for_class(
        &self,
        class: &str,
    ) -> Result<Option<Arc<dyn EntityManagerInterface>>, Thrown> {
        self.get_registry()?
            .get_manager_for_class(class)?
            .map(entity_manager)
            .transpose()
    }

    /// `getRegistry()`.
    fn get_registry(&self) -> Result<&Arc<dyn ManagerRegistry>, Thrown> {
        self.registry.as_ref().ok_or_else(|| {
            Thrown::new(
                "LogicException",
                "Doctrine must be installed to use the entity features of AutocompleteBundle.",
                0,
            )
        })
    }
}

/// The manager as an ORM entity manager (the return type
/// `EntityManagerInterface`).
fn entity_manager(
    manager: Arc<dyn ObjectManager>,
) -> Result<Arc<dyn EntityManagerInterface>, Thrown> {
    entity_manager_of(manager).ok_or_else(|| {
        Thrown::new(
            "TypeError",
            "Symfony\\UX\\Autocomplete\\Doctrine\\DoctrineRegistryWrapper::getManagerForClass(): Return value must be of type Doctrine\\ORM\\EntityManagerInterface, Doctrine\\Persistence\\ObjectManager returned",
            0,
        )
    })
}
