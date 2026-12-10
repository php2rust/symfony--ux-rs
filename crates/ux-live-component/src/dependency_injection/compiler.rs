//! The bundle's compiler passes.
//!
//! Upstream: none

pub mod component_default_action_pass;
pub mod live_component_pass;
pub mod optional_dependency_pass;

use php_value::{Key, PhpArray, Value};

/// `$tags[0][$key] ?? null`: the first tag's entry.
fn first_tag(tags: &PhpArray, key: &str) -> Option<Value> {
    match tags.values().next() {
        Some(Value::Array(tag)) => tag.get(&Key::from(key)).filter(|v| !v.is_null()).cloned(),
        _ => None,
    }
}
