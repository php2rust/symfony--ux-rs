//! Port of `Symfony\UX\LiveComponent\Util\LiveFormUtility`: the paths of
//! a form's data, and whether a form view has errors.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/LiveFormUtility.php

use php_value::{Key, PhpArray, Value};
use symfony_form::form_view::FormViewRef;

/// `removePathsNotInData($paths, $data)`: the paths (`post.title`) whose
/// every part is a key at its level of `data`, in order.
#[must_use]
pub fn remove_paths_not_in_data(paths: &[String], data: &PhpArray) -> Vec<String> {
    paths
        .iter()
        .filter(|path| {
            let mut level = Value::Array(data.clone());
            for part in path.split('.') {
                let Value::Array(array) = level else {
                    return false;
                };
                // array_key_exists(): a numeric string is an int key
                let Some(value) = array.get(&Key::from(part)) else {
                    return false;
                };
                level = value.clone();
            }
            // key was found at all levels
            true
        })
        .cloned()
        .collect()
}

/// `countValues($values)`: counts the values of a form the way PHP counts
/// the fields of a request: an empty array counts as one value.
#[must_use]
pub fn count_values(values: &PhpArray) -> usize {
    values
        .values()
        .map(|value| match value {
            Value::Array(values) if !values.is_empty() => count_values(values),
            _ => 1,
        })
        .sum()
}

/// `doesFormContainAnyErrors($formView)`: a non-empty `errors` var on the
/// view or on any child.
#[must_use]
pub fn does_form_contain_any_errors(form_view: &FormViewRef) -> bool {
    // ($formView->vars['errors'] ?? null) && \count(...) > 0
    let has_errors = match form_view.var("errors") {
        Value::Array(errors) => !errors.is_empty(),
        Value::Null => false,
        // \count() of a Countable (FormErrorIterator)
        Value::Object(errors) => errors
            .php_count()
            .and_then(Result::ok)
            .map(|count| count > 0)
            .or_else(|| {
                errors
                    .call_method("count", &[])
                    .and_then(Result::ok)
                    .map(|count| count.is_truthy())
            })
            .unwrap_or_default(),
        other => other.is_truthy(),
    };
    if has_errors {
        return true;
    }

    form_view
        .children()
        .iter()
        .any(|(_, child)| does_form_contain_any_errors(child))
}
