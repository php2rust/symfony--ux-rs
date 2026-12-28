//! The form fixtures `Tests\Fixtures\Form\FormWithManyDifferentFieldsType`
//! and `ComplexFieldType`, as hand-written form types.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a form type is shared (FormTypeRef is an Arc), as symfony-form's registry needs"
)]

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_doctrine_bridge::form::types::entity_type;
use symfony_form::callable::Callable;
use symfony_form::exception::Error as FormError;
use symfony_form::extension::core::types::{
    checkbox_type, choice_type, file_type, hidden_type, range_type, text_type, textarea_type,
};
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_interface::FormRef;
use symfony_form::form_registry;
use symfony_form::form_type_interface::{FormTypeInterface, FormTypeRef};
use symfony_form::form_view::FormViewRef;

use crate::form_components::constraint;

const CATEGORY_FIXTURE_ENTITY: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\CategoryFixtureEntity";
const LENGTH: &str = "Symfony\\Component\\Validator\\Constraints\\Length";

/// `Tests\Fixtures\Form\ComplexFieldType`.
pub struct ComplexFieldType;

impl ComplexFieldType {
    pub const CLASS: &'static str =
        "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Form\\ComplexFieldType";
}

impl FormTypeInterface for ComplexFieldType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), FormError> {
        builder.add(
            BuilderChild::from("sub_field"),
            Some(text_type::CLASS),
            PhpArray::new(),
        )?;
        Ok(())
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        _form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), FormError> {
        // try to confuse ComponentWithFormTrait
        // mimics what autocomplete does
        view.set_var("compound", Value::Bool(false));
        view.set_var("compound_data", Value::Bool(true));
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `Tests\Fixtures\Form\FormWithManyDifferentFieldsType`.
pub struct FormWithManyDifferentFieldsType;

impl FormWithManyDifferentFieldsType {
    pub const CLASS: &'static str =
        "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Form\\FormWithManyDifferentFieldsType";
}

/// `['Bar Group' => ['Bar Label' => 'ok', 'Foo Label' => 'foo_value'], 'foo' => 1]`.
fn grouped_choices() -> Value {
    Value::Array(php_array! {
        "Bar Group" => Value::Array(php_array! { "Bar Label" => "ok", "Foo Label" => "foo_value" }),
        "foo" => 1,
    })
}

impl FormTypeInterface for FormWithManyDifferentFieldsType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    #[expect(clippy::too_many_lines, reason = "one call per field, as upstream")]
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), FormError> {
        let foo_bar = || Value::Array(php_array! { "foo" => 1, "bar" => 2 });
        let bar_foo = || Value::Array(php_array! { "bar" => 2, "foo" => 1 });
        let is_int = Callable::new(|arguments| {
            Ok(Value::Bool(matches!(
                arguments.first(),
                Some(Value::Int(_))
            )))
        });
        let too_long = constraint(
            LENGTH,
            &[
                ("max", Value::Int(5)),
                ("maxMessage", Value::from("textarea is too long")),
            ],
        );
        // static fn ($choice) => 1 === $choice ? ['disabled' => true] : []
        let first_disabled = Callable::new(|arguments| {
            Ok(Value::Array(match arguments.first() {
                Some(Value::Int(1)) => php_array! { "disabled" => true },
                _ => PhpArray::new(),
            }))
        });
        let fields: Vec<(&str, &str, PhpArray)> = vec![
            ("text", text_type::CLASS, PhpArray::new()),
            (
                "textarea",
                textarea_type::CLASS,
                php_array! { "constraints" => Value::Array(PhpArray::list([too_long])) },
            ),
            ("range", range_type::CLASS, PhpArray::new()),
            (
                "choice",
                choice_type::CLASS,
                php_array! { "choices" => foo_bar(), "required" => false },
            ),
            (
                "choice_required_with_placeholder",
                choice_type::CLASS,
                php_array! { "choices" => bar_foo(), "placeholder" => "foo" },
            ),
            (
                "choice_required_with_empty_placeholder",
                choice_type::CLASS,
                php_array! { "choices" => bar_foo(), "placeholder" => "" },
            ),
            (
                "choice_required_without_placeholder",
                choice_type::CLASS,
                php_array! { "choices" => bar_foo() },
            ),
            (
                "choice_required_without_placeholder_and_choice_group",
                choice_type::CLASS,
                php_array! { "choices" => grouped_choices() },
            ),
            (
                "choice_required_with_preferred_choices_array",
                choice_type::CLASS,
                php_array! {
                    "choices" => grouped_choices(),
                    "preferred_choices" => Value::Array(PhpArray::list([Value::from("foo_value")])),
                },
            ),
            (
                "choice_required_with_preferred_choices_callback",
                choice_type::CLASS,
                php_array! { "choices" => grouped_choices(), "preferred_choices" => is_int.to_value() },
            ),
            (
                "choice_required_with_empty_preferred_choices",
                choice_type::CLASS,
                php_array! { "choices" => grouped_choices(), "preferred_choices" => Value::Array(PhpArray::new()) },
            ),
            (
                "choice_expanded",
                choice_type::CLASS,
                php_array! { "choices" => foo_bar(), "expanded" => true },
            ),
            (
                "choice_multiple",
                choice_type::CLASS,
                php_array! { "choices" => foo_bar(), "expanded" => true, "multiple" => true },
            ),
            (
                "choice_multiple_disabled",
                choice_type::CLASS,
                php_array! {
                    "choices" => foo_bar(),
                    "expanded" => true,
                    "multiple" => true,
                    "choice_attr" => first_disabled.to_value(),
                },
            ),
            (
                "choice_expanded_disabled",
                choice_type::CLASS,
                php_array! {
                    "choices" => foo_bar(),
                    "expanded" => true,
                    "choice_attr" => first_disabled.to_value(),
                },
            ),
            (
                "select_multiple",
                choice_type::CLASS,
                php_array! { "choices" => foo_bar(), "multiple" => true },
            ),
            (
                "entity",
                entity_type::CLASS,
                php_array! { "class" => CATEGORY_FIXTURE_ENTITY, "choice_label" => "name" },
            ),
            ("checkbox", checkbox_type::CLASS, PhpArray::new()),
            ("checkbox_checked", checkbox_type::CLASS, PhpArray::new()),
            (
                "checkbox_checked_disabled",
                checkbox_type::CLASS,
                php_array! { "disabled" => true },
            ),
            ("file", file_type::CLASS, PhpArray::new()),
            ("hidden", hidden_type::CLASS, PhpArray::new()),
            ("complexType", ComplexFieldType::CLASS, PhpArray::new()),
        ];
        for (name, type_, options) in fields {
            builder.add(BuilderChild::from(name), Some(type_), options)?;
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Declares the form types to symfony-form's registry.
pub fn register() {
    form_registry::register_type(ComplexFieldType::CLASS, || -> FormTypeRef {
        Arc::new(ComplexFieldType)
    });
    form_registry::register_type(FormWithManyDifferentFieldsType::CLASS, || -> FormTypeRef {
        Arc::new(FormWithManyDifferentFieldsType)
    });
}
