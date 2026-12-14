//! PHP's array functions the package calls, on [`PhpArray`]s.
//!
//! Upstream: none

use php_value::{Key, PhpArray, Value};

/// `array_merge($a, $b)`: string keys of `b` replace those of `a`;
/// integer keys are renumbered from 0.
#[must_use]
pub fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                // a fresh array has room for every element
                let _ = merged.push(value.clone());
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

/// `array_diff_key($a, $b)`: the elements of `a` whose key `b` has not.
#[must_use]
pub fn array_diff_key(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut diff = PhpArray::new();
    for (key, value) in a.iter() {
        if !b.contains_key(key) {
            diff.insert(key.clone(), value.clone());
        }
    }
    diff
}

/// `unset($array[$name])`.
pub fn unset(array: &mut PhpArray, name: &str) {
    array.remove(&Key::from(name));
}

/// `$array[$name] = $value`.
pub fn set(array: &mut PhpArray, name: &str, value: impl Into<Value>) {
    array.insert(Key::from(name), value.into());
}
