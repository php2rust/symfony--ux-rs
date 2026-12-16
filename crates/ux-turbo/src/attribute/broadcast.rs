//! Port of `Symfony\UX\Turbo\Attribute\Broadcast`: the `#[Broadcast]`
//! attribute of an entity class, with its broadcaster options.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Attribute/Broadcast.php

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
