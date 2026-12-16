//! Port of `Symfony\UX\Turbo\Bridge\Mercure\TopicSet` (deprecated since
//! Symfony UX 3.1): the topics of the deprecated `turbo_stream_listen()`.
//!
//! PHP triggers the deprecation when it loads the class file, once per
//! process; here when the first `TopicSet` of the thread is made.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Bridge/Mercure/TopicSet.php

use std::cell::Cell;

use php_value::{PhpArray, PhpObject, Value};
use symfony_deprecation_contracts::trigger_deprecation;

/// `TopicSet::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Bridge\\Mercure\\TopicSet";

thread_local! {
    /// Whether the class "file" was loaded on this thread.
    static LOADED: Cell<bool> = const { Cell::new(false) };
}

/// `final class TopicSet`.
#[derive(Debug, Clone, PartialEq)]
pub struct TopicSet {
    topics: PhpArray,
}

impl TopicSet {
    /// `new TopicSet($topics)`: strings and objects.
    #[must_use]
    pub fn new(topics: PhpArray) -> Self {
        if !LOADED.with(|loaded| loaded.replace(true)) {
            trigger_deprecation(
                b"symfony/ux-turbo",
                b"3.1",
                format!(
                    "The \"{CLASS}\" class is deprecated since Symfony UX 3.1 and will be removed in 4.0."
                )
                .as_bytes(),
            );
        }
        Self { topics }
    }

    /// `getTopics()`.
    #[must_use]
    pub const fn get_topics(&self) -> &PhpArray {
        &self.topics
    }

    /// The set as a PHP object.
    #[must_use]
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }
}

impl PhpObject for TopicSet {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("topics", Value::Array(self.topics.clone()));
        properties
    }
}
