//! Port of `Symfony\UX\Turbo\Bridge\Mercure\TopicResolver`: the Mercure
//! topics of strings, entity class names and entities.
//!
//! PHP's `class_exists($topic)` is [`crate::php::class_exists`]: a class
//! the program declared.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Bridge/Mercure/TopicResolver.php

use mercure::ProtocolVersion;
use mercure::hub_interface::SharedHub;
use php_value::url::rawurlencode;
use php_value::{PhpArray, Value};

use super::broadcaster::{TOPIC_PATTERN, get_entity_topic};
use crate::broadcaster::id_accessor::IdAccessor;
pub use crate::classes::TOPIC_RESOLVER as CLASS;
use crate::error::{Error, Result};
use crate::php::class_exists;

/// The `{id}` variable of the URI template of a class's entities.
const URI_TEMPLATE_ID: &str = concat!("{", "id", "}");

/// The topics of the protocol 1.0: exact topics, or patterns by matcher
/// type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum V1Topics {
    /// A list of exact topics.
    Exact(Vec<String>),
    /// The patterns of each matcher type (`exact`, `urlpattern`), in
    /// order of first use.
    Matchers(Vec<(String, Vec<String>)>),
}

impl V1Topics {
    /// The topics as `mercure()` and `Grant` take them.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let list = |topics: &[String]| {
            Value::Array(PhpArray::list(
                topics.iter().map(|t| Value::from(t.as_str())),
            ))
        };
        match self {
            Self::Exact(topics) => list(topics),
            Self::Matchers(matchers) => {
                let mut array = PhpArray::new();
                for (kind, patterns) in matchers {
                    array.insert(kind.as_str(), list(patterns));
                }
                Value::Array(array)
            }
        }
    }
}

/// `final class TopicResolver`.
#[derive(Debug, Clone)]
pub struct TopicResolver {
    id_accessor: IdAccessor,
}

/// `rawurlencode($string)`.
pub(crate) fn raw_url_encode(string: &str) -> String {
    String::from_utf8_lossy(&rawurlencode(string.as_bytes())).into_owned()
}

/// `sprintf(Broadcaster::TOPIC_PATTERN, $class, $id)`.
pub(crate) fn topic(class: &str, id: &str) -> String {
    TOPIC_PATTERN.replacen("%s", class, 1).replacen("%s", id, 1)
}

/// `!preg_match('/[^a-zA-Z0-9_\x7f-\xff\\\\]/', $topic)`: only the bytes
/// of a class name.
fn looks_like_a_class(topic: &[u8]) -> bool {
    topic
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x7f || b == b'\\')
}

impl TopicResolver {
    /// `new TopicResolver($idAccessor)`.
    #[must_use]
    pub const fn new(id_accessor: IdAccessor) -> Self {
        Self { id_accessor }
    }

    /// `TopicResolver::speaksProtocolV1($hub)`.
    #[must_use]
    pub fn speaks_protocol_v1(hub: Option<&SharedHub>) -> bool {
        hub.is_some_and(|hub| hub.protocol_version() == ProtocolVersion::V1)
    }

    /// `resolveForProtocolV0($topics)`: topics, as the 0.x protocol and
    /// the "topic" query parameter take them.
    ///
    /// # Errors
    ///
    /// `\LogicException` for an entity without an identifier, and the
    /// identifier accessor's errors.
    pub fn resolve_for_protocol_v0(&self, topics: &[Value]) -> Result<Vec<String>> {
        let mut resolved: Vec<String> = Vec::new();
        for topic in topics {
            let (_, topic) = self.resolve(topic, false)?;
            if !resolved.contains(&topic) {
                resolved.push(topic);
            }
        }
        Ok(resolved)
    }

    /// `resolveForProtocolV1($topics)`: topics as `mercure()` and `Grant`
    /// take them: a list of exact topics, or patterns per matcher type.
    ///
    /// # Errors
    ///
    /// As [`Self::resolve_for_protocol_v0`].
    pub fn resolve_for_protocol_v1(&self, topics: &[Value]) -> Result<V1Topics> {
        let mut matchers: Vec<(String, Vec<String>)> = Vec::new();
        for topic in topics {
            let (kind, pattern) = self.resolve(topic, true)?;
            match matchers.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, patterns)) => {
                    if !patterns.contains(&pattern) {
                        patterns.push(pattern);
                    }
                }
                None => matchers.push((kind.to_owned(), vec![pattern])),
            }
        }
        if matchers.len() == 1 && matchers[0].0 == "exact" {
            return Ok(V1Topics::Exact(matchers.remove(0).1));
        }
        Ok(V1Topics::Matchers(matchers))
    }

    /// `resolve($topic, $protocolV1)`: the matcher type and the pattern.
    fn resolve(&self, topic: &Value, protocol_v1: bool) -> Result<(&'static str, String)> {
        if let Value::Object(object) = topic {
            let class = object.class().to_owned();
            let id = self
                .id_accessor
                .get_entity_id(topic)?
                .filter(|id| !id.is_empty());
            let Some(id) = id else {
                return Err(Error::logic(format!(
                    "Cannot listen to entity of class \"{class}\" as the PropertyAccess component is not installed. Try running \"composer require symfony/property-access\"."
                )));
            };
            let id: Vec<Value> = id.values().cloned().collect();
            return Ok(("exact", get_entity_topic(&class, &id)));
        }

        let topic = topic
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        if looks_like_a_class(topic.as_bytes()) && class_exists(&topic) {
            return Ok(if protocol_v1 {
                ("urlpattern", self::topic(&raw_url_encode(&topic), ":id"))
            } else {
                (
                    "exact",
                    self::topic(&raw_url_encode(&topic), URI_TEMPLATE_ID),
                )
            });
        }

        Ok(("exact", topic))
    }
}
