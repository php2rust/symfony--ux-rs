//! Port of tests/Unit/Form/ComponentWithFormTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Form/ComponentWithFormTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc, as PHPUnit shares the test case"
)]

use std::rc::Rc;

use foundry::factory::{Attributes, Factory};
use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::test::test_container::TestContainer;

use crate::form_components::FORM_WITH_MANY_DIFFERENT_FIELDS_TYPE;
use crate::foundry::{FoundryTest, category_fixture_entity_factory};
use crate::kernel_components::new_form_component;
use crate::test_kernel::{kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Unit\\Form\\ComponentWithFormTest";

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|&v| Value::from(v))))
}

#[test]
fn testFormValues() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let foundry = FoundryTest::kernel(CLASS, &case);

    let category =
        Factory::create_many(category_fixture_entity_factory(), 5, Attributes::default())
            .expect("createMany()");
    let id = category[0]
        .as_object()
        .expect("an entity")
        .call_method("getId", &[])
        .expect("getId()")
        .expect("getId()");

    let container = case.get_container().expect("container");
    let container = TestContainer::from_value(&container).expect("test container");
    let form_factory = container
        .get("form.factory", InvalidBehavior::Exception)
        .expect("form.factory")
        .expect("form.factory");
    let component = new_form_component(FORM_WITH_MANY_DIFFERENT_FIELDS_TYPE, &[form_factory])
        .expect("FormComponentWithManyDifferentFieldsType");
    component.property_store().expect("properties").set(
        "initialData",
        Value::Array(php_array! {
            "choice_multiple" => Value::Array(PhpArray::list([Value::Int(2)])),
            "choice_multiple_disabled" => php_array![1, 2],
            "choice_expanded_disabled" => 1,
            "select_multiple" => Value::Array(PhpArray::list([Value::Int(2)])),
            "checkbox_checked" => true,
            "checkbox_checked_disabled" => true,
        }),
    );
    component
        .call_method("initializeForm", &[Value::Array(PhpArray::new())])
        .expect("initializeForm()")
        .expect("initializeForm()");

    let expected = Value::Array(php_array! {
        "text" => "",
        "textarea" => "",
        "range" => "",
        "choice" => "",
        "choice_required_with_placeholder" => "",
        "choice_required_with_empty_placeholder" => "",
        "choice_required_without_placeholder" => "2",
        "choice_required_without_placeholder_and_choice_group" => "ok",
        "choice_required_with_preferred_choices_array" => "foo_value",
        "choice_required_with_preferred_choices_callback" => "1",
        "choice_required_with_empty_preferred_choices" => "ok",
        "choice_expanded" => "",
        "choice_multiple" => list(&["2"]),
        // disabled choices are never submitted by browsers, so their values
        // must not appear here even when initially selected
        "choice_multiple_disabled" => list(&["2"]),
        "choice_expanded_disabled" => "",
        "select_multiple" => list(&["2"]),
        "entity" => Value::from(id.to_php_string().expect("(string) $id")),
        "checkbox" => Value::Null,
        "checkbox_checked" => "1",
        "checkbox_checked_disabled" => Value::Null,
        "file" => "",
        "hidden" => "",
        "complexType" => Value::Array(php_array! { "sub_field" => "" }),
    });
    let actual = component
        .properties()
        .get(&Key::from("formValues"))
        .cloned()
        .unwrap_or_default();
    assert!(expected.identical(&actual), "{actual:?}");

    drop(foundry);
    case.tear_down().expect("tearDown()");
}
