//! Port of `Symfony\UX\Turbo\Twig\TurboRuntime`: the runtime of the
//! `turbo_*` Twig functions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Twig/TurboRuntime.php

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_deprecation_contracts::trigger_deprecation;
use twig::Environment;

use crate::bridge::mercure::topic_set::TopicSet;
use crate::error::{Error, Result};
use crate::locator::Locator;
use crate::stream_source_renderer_interface::StreamSourceRendererInterface;
use crate::turbo_frame::TurboFrame;
use crate::twig::turbo_stream_listen_renderer_interface::TurboStreamListenRendererInterface;

/// `TurboRuntime::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Twig\\TurboRuntime";

/// `final class TurboRuntime implements RuntimeExtensionInterface`.
#[derive(Debug, Clone)]
pub struct TurboRuntime {
    turbo_stream_listen_renderers: Locator<dyn TurboStreamListenRendererInterface>,
    default_transport: String,
    turbo_frame: TurboFrame,
    stream_source_renderers: Locator<dyn StreamSourceRendererInterface>,
}

impl TurboRuntime {
    /// `new TurboRuntime($turboStreamListenRenderers, $defaultTransport,
    /// $turboFrame, $streamSourceRenderers)`.
    #[must_use]
    pub fn new(
        turbo_stream_listen_renderers: Locator<dyn TurboStreamListenRendererInterface>,
        default_transport: impl Into<String>,
        turbo_frame: TurboFrame,
        stream_source_renderers: Locator<dyn StreamSourceRendererInterface>,
    ) -> Self {
        Self {
            turbo_stream_listen_renderers,
            default_transport: default_transport.into(),
            turbo_frame,
            stream_source_renderers,
        }
    }

    /// `renderTurboStreamFrom($env, $topics, $private, $transport,
    /// $attributes, $subscribe)`: `topics` and `subscribe` are a string, an
    /// object or an array of them.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when the transport does not exist or
    /// for a `subscribe` without `private`, and the renderer's errors.
    pub fn render_turbo_stream_from(
        &self,
        _env: &Environment,
        topics: &Value,
        private: bool,
        transport: Option<&str>,
        attributes: &PhpArray,
        subscribe: Option<&Value>,
    ) -> Result<String> {
        if subscribe.is_some() && !private {
            return Err(Error::invalid_argument(
                "The \"subscribe\" option of turbo_stream_from() needs the \"private\" option.",
            ));
        }

        let transport = transport.unwrap_or(&self.default_transport);
        let Some(renderer) = self.stream_source_renderers.get(transport) else {
            return Err(Error::invalid_argument(format!(
                "The Turbo stream transport \"{transport}\" does not exist."
            )));
        };
        let renderer = renderer?;
        let mut options = PhpArray::new();
        options.insert("private", Value::Bool(private));
        if !attributes.is_empty() {
            options.insert("attributes", Value::Array(attributes.clone()));
        }
        if let Some(subscribe) = subscribe {
            options.insert("subscribe", subscribe.clone());
        }
        renderer.render(topics, &options)
    }

    /// `renderTurboStreamListen($env, $topic, $transport, $options)`.
    ///
    /// Deprecated since Symfony UX 3.1, use
    /// [`Self::render_turbo_stream_from`] or the
    /// `<twig:Turbo:Stream:From>` Twig component instead. Will be removed
    /// in 4.0.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when `options` names another hub than
    /// the transport, or when the transport does not exist, and the
    /// renderer's errors.
    pub fn render_turbo_stream_listen(
        &self,
        env: &Environment,
        topic: &Value,
        transport: Option<&str>,
        mut options: PhpArray,
    ) -> Result<String> {
        trigger_deprecation(
            b"symfony/ux-turbo",
            b"3.1",
            format!(
                "The \"{CLASS}::renderTurboStreamListen()\" method is deprecated since Symfony UX 3.1, use \"{CLASS}::renderTurboStreamFrom()\" or the <twig:Turbo:Stream:From> Twig component instead. It will be removed in 4.0."
            )
            .as_bytes(),
        );

        let transport_value = transport.map_or(Value::Null, Value::from);
        if let Some(hub) = options.get(&Key::from("hub"))
            && !transport_value.identical(hub)
        {
            return Err(Error::invalid_argument(
                "When passing the \"transport\" option, the \"hub\" key in options is not allowed.",
            ));
        }

        let transport = transport.unwrap_or(&self.default_transport);
        options.insert("hub", Value::from(transport));

        let Some(renderer) = self.turbo_stream_listen_renderers.get(transport) else {
            return Err(Error::invalid_argument(format!(
                "The Turbo stream transport \"{transport}\" does not exist."
            )));
        };

        let renderer = renderer?;

        let topic = match topic {
            Value::Array(topics) => TopicSet::new(topics.clone()).into_value(),
            other => other.clone(),
        };

        renderer.render_turbo_stream_listen(env, &topic, &options)
    }

    /// `isTurboFrameRequest()`.
    #[must_use]
    pub fn is_turbo_frame_request(&self) -> bool {
        self.turbo_frame.is_frame_request()
    }

    /// `getTurboFrameRequestId()`.
    #[must_use]
    pub fn get_turbo_frame_request_id(&self) -> Option<PhpString> {
        self.turbo_frame.get_request_id()
    }
}
