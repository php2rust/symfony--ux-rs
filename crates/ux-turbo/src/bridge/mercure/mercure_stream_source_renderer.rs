//! Port of `Symfony\UX\Turbo\Bridge\Mercure\MercureStreamSourceRenderer`.
//!
//! The renderer makes a `<turbo-mercure-stream-source>` element.
//! `MercureBundle` authorizes private topics (the authorization cookie
//! is set as a side effect).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Bridge/Mercure/MercureStreamSourceRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "the renderer keeps the environment that made it"
)]

use std::fmt;
use std::rc::Rc;

use mercure::hub_interface::SharedHub;
use mercure::twig::mercure_extension::MercureExtension;
use php_value::html::htmlspecialchars;
use php_value::{Key, PhpArray, Value};
use twig::Environment;

use super::topic_resolver::TopicResolver;
use crate::broadcaster::id_accessor::IdAccessor;
use crate::broadcaster::twig_broadcaster::twig_exception;
use crate::error::{Error, Result};
use crate::stream_source_renderer_interface::StreamSourceRendererInterface;

/// `MercureStreamSourceRenderer::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Bridge\\Mercure\\MercureStreamSourceRenderer";

/// `final class MercureStreamSourceRenderer implements
/// StreamSourceRendererInterface`.
pub struct MercureStreamSourceRenderer {
    topic_resolver: TopicResolver,
    twig: Rc<Environment>,
    hub_name: String,
    hub: Option<SharedHub>,
}

impl fmt::Debug for MercureStreamSourceRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MercureStreamSourceRenderer")
            .field("hub_name", &self.hub_name)
            .finish_non_exhaustive()
    }
}

/// `$twig->getExtension(MercureExtension::class)`.
pub(crate) fn mercure_extension(env: &Environment) -> Result<MercureExtension> {
    let extension = env
        .extension(MercureExtension::CLASS)
        .map_err(|e| twig_exception(&e))?;
    extension
        .as_any()
        .and_then(|any| any.downcast_ref::<MercureExtension>())
        .cloned()
        .ok_or_else(|| {
            Error::new(
                "TypeError",
                format!(
                    "The \"{}\" extension is not a MercureExtension.",
                    MercureExtension::CLASS
                ),
            )
        })
}

impl MercureStreamSourceRenderer {
    /// `new MercureStreamSourceRenderer($idAccessor, $twig, $hubName,
    /// $hub)`.
    #[must_use]
    pub const fn new(
        id_accessor: IdAccessor,
        twig: Rc<Environment>,
        hub_name: String,
        hub: Option<SharedHub>,
    ) -> Self {
        Self {
            topic_resolver: TopicResolver::new(id_accessor),
            twig,
            hub_name,
            hub,
        }
    }
}

impl StreamSourceRendererInterface for MercureStreamSourceRenderer {
    fn render(&self, topics: &Value, options: &PhpArray) -> Result<String> {
        let private = options
            .get(&Key::from("private"))
            .is_some_and(Value::is_truthy);

        let topics: Vec<Value> = match topics {
            Value::Array(array) => array.values().cloned().collect(),
            other => vec![other.clone()],
        };
        let topic_strings = if TopicResolver::speaks_protocol_v1(self.hub.as_ref()) {
            self.topic_resolver
                .resolve_for_protocol_v1(&topics)?
                .to_value()
        } else {
            let topics = self.topic_resolver.resolve_for_protocol_v0(&topics)?;
            Value::Array(PhpArray::list(
                topics.iter().map(|t| Value::from(t.as_str())),
            ))
        };

        let mut mercure_options = PhpArray::new();
        mercure_options.insert("hub", Value::from(self.hub_name.as_str()));
        if private {
            mercure_options.insert("withCredentials", Value::Bool(true));
            mercure_options.insert("subscribe", topic_strings.clone());
        }

        let mercure = mercure_extension(&self.twig)?;
        let url = mercure
            .mercure(&topic_strings, &mercure_options)
            .map_err(|e| Error::new(e.class().to_owned(), e.message().to_owned()))?;

        Ok(format!(
            "<turbo-mercure-stream-source src=\"{}\"{}></turbo-mercure-stream-source>",
            String::from_utf8_lossy(&htmlspecialchars(url.as_bytes())),
            if private { " private" } else { "" },
        ))
    }
}
