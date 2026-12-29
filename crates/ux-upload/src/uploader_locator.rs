//! The `$uploaders` container of the controller and the listener: the
//! configured uploaders by name.
//!
//! Upstream: none

use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::Arc;

use crate::exception::{Error, Result};
use crate::uploader_interface::{CLASS as UPLOADER_INTERFACE, UploaderInterface};

/// A container that has only uploaders.
pub trait UploaderLocator: Send + Sync {
    /// `has($name) ? get($name) : null`.
    ///
    /// # Errors
    ///
    /// What the container throws, and [`not_an_uploader()`].
    fn find(&self, name: &str) -> Result<Option<Arc<dyn UploaderInterface>>>;
}

impl<S: BuildHasher + Send + Sync> UploaderLocator
    for HashMap<String, Arc<dyn UploaderInterface>, S>
{
    fn find(&self, name: &str) -> Result<Option<Arc<dyn UploaderInterface>>> {
        Ok(self.get(name).cloned())
    }
}

/// The `\LogicException` for a service that is no uploader.
#[must_use]
pub fn not_an_uploader(name: &str) -> Error {
    Error::thrown(
        "LogicException",
        format!("Uploader service \"{name}\" must implement \"{UPLOADER_INTERFACE}\"."),
    )
}
