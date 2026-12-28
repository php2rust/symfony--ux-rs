//! Port of `Symfony\UX\Turbo\Bridge\Mercure\Broadcaster`: publishes the
//! rendered Turbo Stream of an entity to a Mercure hub.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Bridge/Mercure/Broadcaster.php

use mercure::hub_interface::SharedHub;
use mercure::update::Update;
use php_value::ops::to_int;
use php_value::{Key, PhpArray, Value};
use symfony_expression_language::expression_language::ExpressionLanguage;

use super::topic_resolver::{raw_url_encode, topic};
use crate::broadcaster::broadcaster_interface::BroadcasterInterface;
pub use crate::classes::MERCURE_BROADCASTER as CLASS;
use crate::doctrine::class_util::get_entity_class;
use crate::error::{Error, Result};

/// `Broadcaster::TOPIC_PATTERN` (internal).
pub const TOPIC_PATTERN: &str = "https://symfony.com/ux-turbo/%s/%s";

/// `final class Broadcaster implements BroadcasterInterface`.
///
/// PHP makes an expression language when symfony/expression-language is
/// installed: here it always is.
#[derive(Debug)]
pub struct Broadcaster {
    name: String,
    hub: SharedHub,
    expression_language: ExpressionLanguage,
}

/// `isset($options[$key])`.
fn isset<'a>(options: &'a PhpArray, key: &str) -> Option<&'a Value> {
    options.get(&Key::from(key)).filter(|v| !v.is_null())
}

/// `Broadcaster::getEntityTopic($class, $id)` (`@internal`): the topic of
/// the entity with the identifier values `id`.
pub(crate) fn get_entity_topic(class: &str, id: &[Value]) -> String {
    let values: Vec<String> = id
        .iter()
        .map(|value| {
            let value = raw_url_encode(&string(value));
            // A "-" in a value of a composite identifier must not be confused with the separator of the values
            if id.len() > 1 {
                value.replace('-', "%2D")
            } else {
                value
            }
        })
        .collect();
    topic(&raw_url_encode(class), &values.join("-"))
}

/// `(array) $value`.
fn to_list(value: &Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(array) => array.values().cloned().collect(),
        other => vec![other.clone()],
    }
}

/// A value as a string (`string` parameters, coercive mode).
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

impl Broadcaster {
    /// `new Broadcaster($name, $hub)`.
    #[must_use]
    pub fn new(name: impl Into<String>, hub: SharedHub) -> Self {
        Self {
            name: name.into(),
            hub,
            expression_language: ExpressionLanguage::new(),
        }
    }
}

impl BroadcasterInterface for Broadcaster {
    fn broadcast(&self, entity: &Value, _action: &str, options: &PhpArray) -> Result<()> {
        if let Some(transports) = isset(options, "transports")
            && !to_list(transports)
                .iter()
                .any(|t| t.identical(&Value::from(self.name.as_str())))
        {
            return Ok(());
        }

        let entity_class = get_entity_class(entity);

        let Some(rendered_action) = isset(options, "rendered_action") else {
            return Err(Error::invalid_argument(format!(
                "Cannot broadcast entity of class \"{entity_class}\" as option \"rendered_action\" is missing."
            )));
        };

        if isset(options, "topics").is_none() && isset(options, "id").is_none() {
            return Err(Error::invalid_argument(format!(
                "Cannot broadcast entity of class \"{entity_class}\": either option \"topics\" or \"id\" is missing, or the PropertyAccess component is not installed. Try running \"composer require property-access\"."
            )));
        }

        let mut topics: Vec<Value> = Vec::new();
        for topic in to_list(isset(options, "topics").unwrap_or(&Value::Null)) {
            let Value::String(text) = &topic else {
                topics.push(topic);
                continue;
            };
            let Some(expression) = text.as_bytes().strip_prefix(b"@=") else {
                topics.push(topic);
                continue;
            };
            let mut values = PhpArray::new();
            values.insert("entity", entity.clone());
            let evaluated = self
                .expression_language
                .evaluate(String::from_utf8_lossy(expression).into_owned(), &values)
                .map_err(|e| Error::new(e.class().name(), e.message().to_string_lossy()))?;
            topics.push(evaluated);
        }

        if topics.is_empty() {
            let Some(id) = isset(options, "id") else {
                return Err(Error::invalid_argument(format!(
                    "Cannot broadcast entity of class \"{entity_class}\": the option \"topics\" is empty and \"id\" is missing."
                )));
            };
            topics.push(Value::from(get_entity_topic(&entity_class, &to_list(id))));
        }

        let update = Update::new(
            topics.iter().map(string).collect::<Vec<_>>(),
            string(rendered_action),
            isset(options, "private").is_some_and(Value::is_truthy),
            isset(options, "sse_id").map(string),
            isset(options, "sse_type").map(string),
            isset(options, "sse_retry").map(to_int),
        );
        self.hub
            .publish(&update)
            .map_err(|e| Error::new(e.class(), e.message()))?;
        Ok(())
    }
}
