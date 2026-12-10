//! Port of `Symfony\UX\LiveComponent\Util\TwigAttributeHelperFactory`
//! (internal): makes the collection of the live controller element's
//! attributes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/TwigAttributeHelperFactory.php

use crate::util::live_attributes_collection::LiveAttributesCollection;

/// `final class TwigAttributeHelperFactory`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TwigAttributeHelperFactory;

impl TwigAttributeHelperFactory {
    /// `new TwigAttributeHelperFactory()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `create()`: an empty collection.
    #[must_use]
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "a method of the service, as upstream's"
    )]
    pub fn create(&self) -> LiveAttributesCollection {
        LiveAttributesCollection::new()
    }
}
