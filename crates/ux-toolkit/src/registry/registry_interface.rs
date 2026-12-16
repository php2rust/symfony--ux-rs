//! `RegistryInterface`: a source of kits.
//!
//! Upstream: symfony/ux-toolkit src/Registry/RegistryInterface.php

use std::any::Any;
use std::fmt::Debug;

use crate::exception::Result;
use crate::kit::Kit;

/// `interface RegistryInterface`. The static `supports($kitName)` is an
/// associated function of each registry.
pub trait RegistryInterface: Debug + Any + Send + Sync {
    /// `getKit($kitName)`.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` (or `\InvalidArgumentException`) when the kit
    /// does not exist.
    fn get_kit(&self, kit_name: &str) -> Result<Kit>;

    /// The registry as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}
