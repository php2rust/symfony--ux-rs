//! The `Symfony\UX\Map\Bridge\Google\Renderer` namespace.
//!
//! Upstream: none

pub mod google_renderer;
pub mod google_renderer_factory;

pub use google_renderer::GoogleRenderer;
pub use google_renderer_factory::GoogleRendererFactory;
use php_value::{Key, PhpArray, Value};

/// `[...$array]` appended to `into`: string keys are kept, integer keys
/// are renumbered.
pub(crate) fn spread(into: &mut PhpArray, array: &PhpArray) {
    for (key, value) in array.iter() {
        match key {
            Key::Int(_) => push(into, value.clone()),
            Key::Str(_) => into.insert(key.clone(), value.clone()),
        }
    }
}

/// `$array[] = $value`; an array full up to `PHP_INT_MAX` is out of reach
/// here.
pub(crate) fn push(into: &mut PhpArray, value: Value) {
    let _full = into.push(value);
}

/// `array_filter($array)`: the elements that are truthy.
pub(crate) fn array_filter(array: &PhpArray) -> PhpArray {
    let mut filtered = PhpArray::new();
    for (key, value) in array.iter() {
        if value.is_truthy() {
            filtered.insert(key.clone(), value.clone());
        }
    }
    filtered
}
