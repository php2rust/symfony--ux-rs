//! Port of `Symfony\UX\Turbo\Attribute\Broadcast`: the `#[Broadcast]`
//! attribute of an entity class, with its broadcaster options.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Attribute/Broadcast.php

use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

use php_value::{Key, PhpArray, Value};

/// `#[\Attribute(\Attribute::TARGET_CLASS | \Attribute::IS_REPEATABLE)]
/// final class Broadcast`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Broadcast {
    /// `$this->options`: any option supported by the broadcaster.
    pub options: PhpArray,
}

impl Broadcast {
    /// `Broadcast::class`.
    pub const CLASS: &'static str = "Symfony\\UX\\Turbo\\Attribute\\Broadcast";
    /// `Broadcast::ACTION_CREATE`.
    pub const ACTION_CREATE: &'static str = "create";
    /// `Broadcast::ACTION_UPDATE`.
    pub const ACTION_UPDATE: &'static str = "update";
    /// `Broadcast::ACTION_REMOVE`.
    pub const ACTION_REMOVE: &'static str = "remove";

    /// `new Broadcast(...$options)`: `options` holds the arguments, the
    /// named ones by name. One array of string keys as the only
    /// positional argument is the options.
    #[must_use]
    pub fn new(options: PhpArray) -> Self {
        let keys: Vec<&Key> = options.keys().collect();
        if keys == [&Key::Int(0)]
            && let Some(Value::Array(first)) = options.get(&Key::Int(0))
            && matches!(first.keys().next(), Some(Key::Str(_)))
        {
            return Self {
                options: first.clone(),
            };
        }
        Self { options }
    }
}

/// The `#[Broadcast]` attributes of the classes a program declares, by
/// lower-case class name: PHP reads them by reflection, Rust only knows
/// the ones declared with [`declare_class_attributes`].
static CLASS_ATTRIBUTES: LazyLock<RwLock<HashMap<String, Vec<Broadcast>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// The lookup key of a class name.
fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// Declares the `#[Broadcast]` attributes of the class `class`, in their
/// order, replacing an earlier declaration.
pub fn declare_class_attributes(class: &str, attributes: Vec<Broadcast>) {
    if let Ok(mut classes) = CLASS_ATTRIBUTES.write() {
        classes.insert(key(class), attributes);
    }
}

/// `(new \ReflectionClass($class))->getAttributes(Broadcast::class)`,
/// each `->newInstance()`: the declared attributes, none for a class
/// that declares none.
#[must_use]
pub fn class_attributes(class: &str) -> Vec<Broadcast> {
    CLASS_ATTRIBUTES
        .read()
        .ok()
        .and_then(|classes| classes.get(&key(class)).cloned())
        .unwrap_or_default()
}
