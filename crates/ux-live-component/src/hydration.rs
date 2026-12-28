//! The `Symfony\UX\LiveComponent\Hydration` namespace: what hydrates the
//! objects of live props that the hydrator does not know.
//!
//! Upstream: symfony/ux-live-component src/Hydration/HydrationExtensionInterface.php

#[cfg(feature = "doctrine-orm")]
pub mod doctrine_entity_hydration_extension;

use php_value::{Object, Thrown, Value};

/// `HydrationExtensionInterface`.
pub trait HydrationExtensionInterface {
    /// `supports($className)`.
    fn supports(&self, class_name: &str) -> bool;

    /// `hydrate($value, $className)`: the object, or `null`.
    ///
    /// # Errors
    ///
    /// What the extension throws.
    fn hydrate(&self, value: &Value, class_name: &str) -> Result<Option<Object>, Thrown>;

    /// `dehydrate($object)`.
    ///
    /// # Errors
    ///
    /// What the extension throws.
    fn dehydrate(&self, object: &Object) -> Result<Value, Thrown>;

    /// `DoctrineEntityHydrationExtension::dehydrateForFingerprint($object)`,
    /// for the extension that is one: the fingerprint calculator asks it
    /// in place of `dehydrate()`. `None` for any other extension.
    ///
    /// # Errors
    ///
    /// What the extension throws.
    fn dehydrate_for_fingerprint(&self, _object: &Object) -> Result<Option<Value>, Thrown> {
        Ok(None)
    }
}
