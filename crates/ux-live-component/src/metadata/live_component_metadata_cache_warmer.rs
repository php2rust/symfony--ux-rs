//! Port of `Symfony\UX\LiveComponent\Metadata\LiveComponentMetadataCacheWarmer`
//! (internal): caches the metadata of the live props of every live
//! component when the cache is warmed up.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Metadata/LiveComponentMetadataCacheWarmer.php
#![expect(
    clippy::disallowed_types,
    reason = "the service locator is shared with the container (Arc), as PHP shares it"
)]

use std::fmt;
use std::sync::Arc;

use php_value::Thrown;

use crate::service_locator::LiveServiceLocator;
use crate::test::test_live_component::twig_thrown;

/// `final class LiveComponentMetadataCacheWarmer`.
pub struct LiveComponentMetadataCacheWarmer {
    container: Arc<dyn LiveServiceLocator>,
    live_component_classes: Vec<String>,
}

impl fmt::Debug for LiveComponentMetadataCacheWarmer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveComponentMetadataCacheWarmer")
            .field("live_component_classes", &self.live_component_classes)
            .finish_non_exhaustive()
    }
}

impl LiveComponentMetadataCacheWarmer {
    /// The class.
    pub const CLASS: &'static str =
        "Symfony\\UX\\LiveComponent\\Metadata\\LiveComponentMetadataCacheWarmer";

    /// `new LiveComponentMetadataCacheWarmer($container,
    /// $liveComponentClasses)`.
    #[must_use]
    pub fn new(
        container: Arc<dyn LiveServiceLocator>,
        live_component_classes: Vec<String>,
    ) -> Self {
        Self {
            container,
            live_component_classes,
        }
    }

    /// `getSubscribedServices()`.
    #[must_use]
    pub const fn get_subscribed_services() -> [&'static str; 1] {
        ["Symfony\\UX\\LiveComponent\\Metadata\\LiveComponentMetadataFactory"]
    }

    /// `warmUp($cacheDir, $buildDir)`: no class to preload.
    ///
    /// # Errors
    ///
    /// What building the metadata factory and its cache throw.
    pub fn warm_up(&self) -> Result<Vec<String>, Thrown> {
        self.container
            .metadata_factory()
            .map_err(|e| twig_thrown(&e))?
            .warm_up(&self.live_component_classes)?;

        Ok(Vec::new())
    }

    /// `isOptional()`.
    #[must_use]
    #[expect(
        clippy::unused_self,
        reason = "the method of a PHP object, called on it"
    )]
    pub const fn is_optional(&self) -> bool {
        true
    }
}
