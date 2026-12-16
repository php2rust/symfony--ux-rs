//! Port of `Symfony\UX\Turbo\Broadcaster\ImuxBroadcaster`: broadcasts to
//! every broadcaster it holds.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Broadcaster/ImuxBroadcaster.php

#![expect(
    clippy::disallowed_types,
    reason = "broadcasters are shared, as the container shares them"
)]

use std::rc::Rc;

use php_value::{PhpArray, Value};

use super::broadcaster_interface::BroadcasterInterface;
pub use crate::classes::IMUX_BROADCASTER as CLASS;
use crate::error::Result;

/// `final class ImuxBroadcaster implements BroadcasterInterface`.
#[derive(Debug, Clone, Default)]
pub struct ImuxBroadcaster {
    broadcasters: Vec<Rc<dyn BroadcasterInterface>>,
}

impl ImuxBroadcaster {
    /// `new ImuxBroadcaster($broadcasters)`.
    #[must_use]
    pub const fn new(broadcasters: Vec<Rc<dyn BroadcasterInterface>>) -> Self {
        Self { broadcasters }
    }
}

impl BroadcasterInterface for ImuxBroadcaster {
    fn broadcast(&self, entity: &Value, action: &str, options: &PhpArray) -> Result<()> {
        for broadcaster in &self.broadcasters {
            broadcaster.broadcast(entity, action, options)?;
        }
        Ok(())
    }
}
