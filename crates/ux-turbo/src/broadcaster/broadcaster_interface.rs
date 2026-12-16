//! Port of `Symfony\UX\Turbo\Broadcaster\BroadcasterInterface`: broadcasts
//! an update of an entity.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Broadcaster/BroadcasterInterface.php

use std::fmt;

use php_value::{PhpArray, Value};

pub use crate::classes::BROADCASTER_INTERFACE as CLASS;
use crate::error::Result;

/// `interface BroadcasterInterface`.
pub trait BroadcasterInterface: fmt::Debug {
    /// `broadcast($entity, $action, $options)`: `options` may hold `id`,
    /// `transports`, `topics`, `template`, `rendered_action`, `private`,
    /// `sse_id`, `sse_type` and `sse_retry`.
    ///
    /// # Errors
    ///
    /// What the broadcaster throws.
    fn broadcast(&self, entity: &Value, action: &str, options: &PhpArray) -> Result<()>;
}
