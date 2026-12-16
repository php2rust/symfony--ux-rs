//! Port of `Symfony\UX\Turbo\Twig\TurboStreamListenRendererInterface`:
//! renders the attributes of the deprecated `turbo_stream_listen()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Twig/TurboStreamListenRendererInterface.php

use php_value::{PhpArray, Value};
use twig::Environment;

use crate::error::Result;

/// `TurboStreamListenRendererInterface::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Twig\\TurboStreamListenRendererInterface";

/// `interface TurboStreamListenRendererInterface`.
pub trait TurboStreamListenRendererInterface {
    /// `renderTurboStreamListen($env, $topic, $eventSourceOptions)`:
    /// `topic` is a string, an object or a `TopicSet`.
    ///
    /// # Errors
    ///
    /// What the renderer throws.
    fn render_turbo_stream_listen(
        &self,
        env: &Environment,
        topic: &Value,
        event_source_options: &PhpArray,
    ) -> Result<String>;
}
