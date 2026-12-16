//! Port of `Symfony\UX\Turbo\Bridge\Mercure\TurboStreamListenRenderer`:
//! the attributes that load the "mercure-turbo-stream" Stimulus
//! controller.
//!
//! Deprecated since Symfony UX 3.1: use [`MercureStreamSourceRenderer`]
//! with `turbo_stream_from()` instead.
//!
//! [`MercureStreamSourceRenderer`]: super::mercure_stream_source_renderer::MercureStreamSourceRenderer
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Bridge/Mercure/TurboStreamListenRenderer.php

use mercure::hub_interface::SharedHub;
use mercure::twig::mercure_extension::MercureExtension;
use php_value::{Key, PhpArray, Value};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::Environment;

use super::mercure_stream_source_renderer::mercure_extension;
use super::topic_resolver::TopicResolver;
use super::topic_set;
use crate::broadcaster::id_accessor::IdAccessor;
use crate::broadcaster::twig_broadcaster::twig_exception;
use crate::error::{Error, Result};
use crate::twig::turbo_stream_listen_renderer_interface::TurboStreamListenRendererInterface;

/// `TurboStreamListenRenderer::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Bridge\\Mercure\\TurboStreamListenRenderer";

/// `\Twig\Error\RuntimeError::class`.
const TWIG_RUNTIME_ERROR: &str = "Twig\\Error\\RuntimeError";

/// `final class TurboStreamListenRenderer implements
/// TurboStreamListenRendererInterface`.
#[derive(Debug, Clone)]
pub struct TurboStreamListenRenderer {
    hub: SharedHub,
    stimulus_helper: StimulusHelper,
    topic_resolver: TopicResolver,
    hub_name: Option<String>,
}

/// `array_values($topic->getTopics())` of a `TopicSet`, else `[$topic]`.
fn topic_list(topic: &Value) -> Vec<Value> {
    if let Value::Object(object) = topic
        && object.class() == topic_set::CLASS
    {
        if let Some(Value::Array(topics)) = object.properties().get(&Key::from("topics")) {
            return topics.values().cloned().collect();
        }
        return Vec::new();
    }
    vec![topic.clone()]
}

impl TurboStreamListenRenderer {
    /// `new TurboStreamListenRenderer($hub, $stimulusHelper, $idAccessor,
    /// $twig, $hubName)`: the environment is the one of each call.
    #[must_use]
    pub const fn new(
        hub: SharedHub,
        stimulus_helper: StimulusHelper,
        id_accessor: IdAccessor,
        hub_name: Option<String>,
    ) -> Self {
        Self {
            hub,
            stimulus_helper,
            topic_resolver: TopicResolver::new(id_accessor),
            hub_name,
        }
    }
}

impl TurboStreamListenRendererInterface for TurboStreamListenRenderer {
    fn render_turbo_stream_listen(
        &self,
        env: &Environment,
        topic: &Value,
        event_source_options: &PhpArray,
    ) -> Result<String> {
        let topic_list = topic_list(topic);

        // The Stimulus controller subscribes with the "topic" query parameter of the protocol 0.x.
        if TopicResolver::speaks_protocol_v1(Some(&self.hub)) {
            return Err(Error::logic(format!(
                "The deprecated turbo_stream_listen() function does not support the Mercure protocol 1.0 spoken by the \"{}\" hub. Use turbo_stream_from() or the <twig:Turbo:Stream:From> Twig component instead.",
                self.hub_name.as_deref().unwrap_or("default")
            )));
        }

        let topics = self.topic_resolver.resolve_for_protocol_v0(&topic_list)?;
        let topics_value = Value::Array(PhpArray::list(
            topics.iter().map(|t| Value::from(t.as_str())),
        ));
        let mut controller_attributes = PhpArray::new();
        controller_attributes.insert("hub", Value::from(self.hub.public_url().as_str()));
        if 1 < topics.len() {
            controller_attributes.insert("topics", topics_value.clone());
        } else {
            // current([]) is false.
            controller_attributes.insert(
                "topic",
                topics
                    .first()
                    .map_or(Value::Bool(false), |t| Value::from(t.as_str())),
            );
        }

        if !event_source_options.is_empty() {
            match mercure_extension(env) {
                Ok(mercure) => {
                    let mut options = event_source_options.clone();
                    let with_credentials = options
                        .get(&Key::from("withCredentials"))
                        .is_some_and(Value::is_truthy);
                    if with_credentials {
                        if options
                            .get(&Key::from("subscribe"))
                            .is_none_or(Value::is_null)
                        {
                            options.insert("subscribe", topics_value.clone());
                        }
                        controller_attributes.insert("withCredentials", Value::Bool(true));
                    }
                    if let Err(error) = mercure_call(&mercure, &topics_value, &options)
                        && !error.is_instance_of(TWIG_RUNTIME_ERROR)
                    {
                        return Err(error);
                    }
                }
                Err(error) if error.is_instance_of(TWIG_RUNTIME_ERROR) => {}
                Err(error) => return Err(error),
            }
        }

        let stimulus_attributes = self.stimulus_helper.create_stimulus_attributes();
        stimulus_attributes
            .add_controller(
                b"symfony/ux-turbo/mercure-turbo-stream",
                &controller_attributes,
                &PhpArray::new(),
                &PhpArray::new(),
            )
            .map_err(|e| twig_exception(&e))?;
        let rendered = stimulus_attributes
            .render()
            .map_err(|e| twig_exception(&e))?;
        Ok(rendered.to_string_lossy().into_owned())
    }
}

/// `$mercure->mercure($topics, $options)`.
fn mercure_call(mercure: &MercureExtension, topics: &Value, options: &PhpArray) -> Result<String> {
    mercure
        .mercure(topics, options)
        .map_err(|e| Error::new(e.class().to_owned(), e.message().to_owned()))
}
