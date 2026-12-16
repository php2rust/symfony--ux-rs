//! tests/Functional: requests to the test kernel through the browser
//! stand-in ([`crate::browser`]).
//!
//! Upstream: none

use php_value::{Object, Value};
use serde_json::Value as Json;

use crate::fixtures::entity::call;

mod autocomplete_form_rendering_test;
mod choice_field_autocompleter_test;
mod custom_autocompleter_test;
mod direct_autocompleter_test;
mod field_autocompleter_test;

/// `$entity->getId()`, as JSON.
pub fn id(entity: &Object) -> Json {
    match call(&Value::Object(entity.clone()), "getId", &[]).expect("getId()") {
        Value::Int(id) => Json::from(id),
        other => panic!("an int id: {other:?}"),
    }
}

/// `(string) $entity->getId()`.
pub fn id_string(entity: &Object) -> String {
    call(&Value::Object(entity.clone()), "getId", &[])
        .expect("getId()")
        .to_php_string_or_stringable()
        .expect("a string id")
        .to_string_lossy()
        .into_owned()
}

/// `$entity->getName()`.
pub fn name(entity: &Object) -> String {
    call(&Value::Object(entity.clone()), "getName", &[])
        .expect("getName()")
        .to_php_string()
        .expect("a name")
        .to_string_lossy()
        .into_owned()
}
