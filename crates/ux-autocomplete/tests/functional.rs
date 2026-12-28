//! tests/Functional: requests to the test kernel through the browser
//! stand-in ([`crate::browser`]).
//!
//! Upstream: none

use php_value::url::http_build_query;
use php_value::{Object, PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::form_type;
use symfony_form::form_builder_interface::BuilderChild;

use crate::browser::Browser;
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

/// `http_build_query($data)`.
pub fn query_string(data: &PhpArray) -> String {
    let query = http_build_query(data, b"&").expect("a query");
    String::from_utf8(query).expect("an ASCII query")
}

/// `http_build_query(['excluded' => $values])`.
pub fn excluded<T: AsRef<str>>(values: &[T]) -> String {
    let values = PhpArray::list(values.iter().map(|value| Value::from(value.as_ref())));
    query_string(&php_array! { "excluded" => values })
}

/// `self::getContainer()->get('form.factory')->createBuilder(options:
/// ['csrf_protection' => false])->add('category', $type, ['extra_options'
/// => $extraOptions])->getForm()->createView()['category']
/// ->vars['attr']['data-symfony--ux-autocomplete--autocomplete-url-value']`.
pub fn category_autocomplete_url(
    browser: &Browser,
    type_: &str,
    extra_options: PhpArray,
) -> String {
    let form_factory = form_factory_of(&browser.service("form.factory")).expect("a form factory");
    let builder = form_factory
        .create_builder(
            form_type::CLASS,
            Value::Null,
            php_array! { "csrf_protection" => false },
        )
        .expect("createBuilder()");
    builder
        .add(
            BuilderChild::from("category"),
            Some(type_),
            php_array! { "extra_options" => extra_options },
        )
        .expect("add()");
    let view = builder
        .get_form()
        .expect("getForm()")
        .create_view(None)
        .expect("createView()");
    let attributes = view.offset_get("category").expect("a view").var("attr");
    attributes
        .as_array()
        .and_then(|attributes| {
            attributes.get(&"data-symfony--ux-autocomplete--autocomplete-url-value".into())
        })
        .and_then(Value::to_php_string)
        .expect("the URL")
        .to_string_lossy()
        .into_owned()
}
