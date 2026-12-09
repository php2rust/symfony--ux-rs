//! Port of `Symfony\UX\Icons\Registry\AutoLockIconRegistry` (internal):
//! persists "on demand" icons to the local icon directory as they are
//! first rendered.
//!
//! Upstream: symfony/ux-icons src/Registry/AutoLockIconRegistry.php

use std::sync;

use psr_log::{ContextValue, LoggerInterface, context};

use crate::exception::Error;
use crate::icon::Icon;
use crate::icon_registry_interface::IconRegistryInterface;
use crate::registry::local_svg_icon_registry::LocalSvgIconRegistry;

/// `AutoLockIconRegistry`.
pub struct AutoLockIconRegistry<R> {
    inner: R,
    local_registry: LocalSvgIconRegistry,
    logger: Option<Box<dyn LoggerInterface>>,
}

impl<R: IconRegistryInterface> AutoLockIconRegistry<R> {
    /// `new AutoLockIconRegistry($inner, $localRegistry, $logger)`.
    pub fn new(
        inner: R,
        local_registry: LocalSvgIconRegistry,
        logger: Option<Box<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            inner,
            local_registry,
            logger,
        }
    }
}

impl<R: IconRegistryInterface> IconRegistryInterface for AutoLockIconRegistry<R> {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        let icon = self.inner.get(name)?;

        if let Err(e) = self
            .local_registry
            .add(&name.replace(':', "/"), &icon.to_html())
            && let Some(logger) = &self.logger
        {
            #[expect(
                clippy::disallowed_types,
                reason = "psr-log's exception context entry is an Arc, as PHP shares a thrown exception"
            )]
            let exception = ContextValue::Exception(sync::Arc::new(e));
            let mut context = context([("name", name)]);
            context.push(("exception".to_owned(), exception));
            #[expect(
                clippy::literal_string_with_formatting_args,
                reason = "a PSR-3 placeholder, replaced by the logger"
            )]
            logger.warning("Could not auto-lock icon \"{name}\".", context);
        }

        Ok(icon)
    }
}
