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
    reason = "the renderer keeps the environment that made it and shares its logger"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use mercure::exception::Error as MercureError;
use mercure::hub_interface::SharedHub;
use mercure::twig::mercure_extension::MercureExtension;
use php_value::html::htmlspecialchars;
use php_value::{Key, PhpArray, PhpString, Value, php_array};
use psr_log::{ContextValue, LoggerInterface};
use twig::Environment;
use twig_html_extra::runtime::html_attr_value;

use super::topic_resolver::TopicResolver;
use crate::broadcaster::id_accessor::IdAccessor;
use crate::broadcaster::twig_broadcaster::twig_exception;
use crate::error::{Error, Result};
use crate::stream_source_renderer_interface::StreamSourceRendererInterface;

/// `MercureStreamSourceRenderer::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Bridge\\Mercure\\MercureStreamSourceRenderer";

/// `RuntimeException::class` of symfony/mercure.
const MERCURE_RUNTIME_EXCEPTION: &str = "Symfony\\Component\\Mercure\\Exception\\RuntimeException";

/// The start of the message for a hub on another domain than the page.
const COOKIE_DOMAIN_ERROR: &str =
    "Unable to create authorization cookie for a hub on the different second-level domain";

/// What `mercure()` threw.
fn mercure_exception(e: &MercureError) -> Error {
    Error::new(e.class().to_owned(), e.message().to_owned())
}

/// `final class MercureStreamSourceRenderer implements
/// StreamSourceRendererInterface`.
pub struct MercureStreamSourceRenderer {
    topic_resolver: TopicResolver,
    twig: Rc<Environment>,
    hub_name: String,
    hub: Option<SharedHub>,
    ignore_cookie_domain_errors: bool,
    logger: Option<Arc<dyn LoggerInterface>>,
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
    /// $hub, $ignoreCookieDomainErrors, $logger)`.
    #[must_use]
    pub const fn new(
        id_accessor: IdAccessor,
        twig: Rc<Environment>,
        hub_name: String,
        hub: Option<SharedHub>,
        ignore_cookie_domain_errors: bool,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            topic_resolver: TopicResolver::new(id_accessor),
            twig,
            hub_name,
            hub,
            ignore_cookie_domain_errors,
            logger,
        }
    }

    /// `resolve($topics)`: the topics as the protocol of the hub takes
    /// them.
    fn resolve(&self, topics: &[Value]) -> Result<Value> {
        if TopicResolver::speaks_protocol_v1(self.hub.as_ref()) {
            let topics = self.topic_resolver.resolve_for_protocol_v1(topics)?;
            return Ok(topics.to_value());
        }
        let topics = self.topic_resolver.resolve_for_protocol_v0(topics)?;
        Ok(Value::Array(PhpArray::list(
            topics.iter().map(|t| Value::from(t.as_str())),
        )))
    }

    /// `renderAttributes($attributes)`: the names and values are resolved
    /// and escaped as twig/html-extra's `html_attr()` does.
    fn render_attributes(&self, attributes: &PhpArray) -> Result<String> {
        let mut html = Vec::new();
        for (name, value) in attributes.iter() {
            let name = match name {
                Key::Int(name) => {
                    return Err(Error::invalid_argument(format!(
                        "The attribute name \"{name}\" is not valid."
                    )));
                }
                Key::Str(name) => name.as_bytes(),
            };
            let reserved = |reason: &str| {
                Error::invalid_argument(format!(
                    "The \"{}\" attribute of <turbo-mercure-stream-source> is reserved, {reason}",
                    String::from_utf8_lossy(name)
                ))
            };
            if name.eq_ignore_ascii_case(b"src") {
                return Err(reserved("it is built from the topics."));
            }
            if name.eq_ignore_ascii_case(b"private") {
                return Err(reserved(
                    "use the \"private\" argument of turbo_stream_from() instead.",
                ));
            }

            let Some(value) = html_attr_value(name, value).map_err(|e| twig_exception(&e))? else {
                continue;
            };
            html.push(b' ');
            html.extend(self.escape(name, b"html_attr_relaxed")?);
            html.extend_from_slice(b"=\"");
            html.extend(self.escape(&value, b"html")?);
            html.push(b'"');
        }
        Ok(String::from_utf8_lossy(&html).into_owned())
    }

    /// `$escaper->escape($string, $strategy)`.
    fn escape(&self, string: &[u8], strategy: &[u8]) -> Result<Vec<u8>> {
        self.twig
            .escaper()
            .escape(
                &Value::String(PhpString::from(string)),
                strategy,
                None,
                false,
            )
            .map(|escaped| {
                escaped
                    .to_php_string()
                    .map_or_default(|s| s.as_bytes().to_vec())
            })
            .map_err(|e| twig_exception(&e))
    }
}

/// `toList($topics)`.
fn to_list(topics: &Value) -> Vec<Value> {
    match topics {
        Value::Array(array) => array.values().cloned().collect(),
        other => vec![other.clone()],
    }
}

impl StreamSourceRendererInterface for MercureStreamSourceRenderer {
    fn render(&self, topics: &Value, options: &PhpArray) -> Result<String> {
        let private = options
            .get(&Key::from("private"))
            .is_some_and(Value::is_truthy);

        let subscribe = options
            .get(&Key::from("subscribe"))
            .filter(|subscribe| !subscribe.is_null());

        let mut topics = to_list(topics);
        let topic_strings = self.resolve(&topics)?;

        let mercure = mercure_extension(&self.twig)?;
        let mut mercure_options = php_array!["hub" => self.hub_name.as_str()];
        let url = mercure
            .mercure(&topic_strings, &mercure_options)
            .map_err(|e| mercure_exception(&e))?;

        if private {
            let grants = match subscribe {
                None => topic_strings,
                Some(subscribe) => {
                    topics.extend(to_list(subscribe));
                    self.resolve(&topics)?
                }
            };
            mercure_options.insert("subscribe", grants);
            if let Err(e) = mercure.mercure(&Value::Null, &mercure_options) {
                if !self.ignore_cookie_domain_errors
                    || e.class() != MERCURE_RUNTIME_EXCEPTION
                    || !e.message().starts_with(COOKIE_DOMAIN_ERROR)
                {
                    return Err(mercure_exception(&e));
                }

                if let Some(logger) = &self.logger {
                    let message = e.message().to_owned();
                    #[expect(
                        clippy::literal_string_with_formatting_args,
                        reason = "the placeholders of a PSR-3 message"
                    )]
                    logger.warning(
                        "The private Turbo stream source of the \"{hub}\" Mercure hub is not rendered, as its authorization cookie cannot be created for the domain of the page: {message}",
                        vec![
                            ("hub".to_owned(), ContextValue::from(self.hub_name.as_str())),
                            ("message".to_owned(), ContextValue::from(message)),
                            ("exception".to_owned(), ContextValue::Exception(Arc::new(e))),
                        ],
                    );
                }

                return Ok(String::new());
            }
        }

        let attributes = match options.get(&Key::from("attributes")) {
            Some(Value::Array(attributes)) => self.render_attributes(attributes)?,
            _ => String::new(),
        };

        Ok(format!(
            "<turbo-mercure-stream-source src=\"{}\"{}{attributes}></turbo-mercure-stream-source>",
            String::from_utf8_lossy(&htmlspecialchars(url.as_bytes())),
            if private { " private" } else { "" },
        ))
    }
}
