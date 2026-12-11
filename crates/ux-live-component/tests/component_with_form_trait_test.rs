//! `ComponentWithFormTrait::initializeForm()` over the upstream fixture
//! form `FormWithManyDifferentFieldsType`, without the kernel: the form
//! factory has the core extension only. Upstream's
//! tests/Unit/Form/ComponentWithFormTest.php (testFormValues) also needs
//! Doctrine (the `entity` field) and `HiddenType`, so this test leaves the
//! `entity` and `hidden` fields and the `constraints` option out; the
//! expected values of the other fields are upstream's.
//!
//! Upstream: none
#![expect(
    clippy::disallowed_types,
    reason = "a form type is shared (FormTypeRef is an Arc), as symfony-form's registry needs"
)]

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_form::callable::Callable;
use symfony_form::exception::Error as FormError;
use symfony_form::extension::core::types::{
    checkbox_type, choice_type, file_type, range_type, text_type, textarea_type,
};
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_interface::FormRef;
use symfony_form::form_type_interface::{FormTypeInterface, FormTypeRef};
use symfony_form::form_view::FormViewRef;
use symfony_form::{form_registry, forms};
use symfony_ux_live_component::component_with_form_trait::{
    ComponentWithFormTrait, Error, FormState,
};

/// `Tests\Fixtures\Form\ComplexFieldType`.
struct ComplexFieldType;

impl ComplexFieldType {
    const CLASS: &'static str =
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
        )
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

/// `Tests\Fixtures\Form\FormWithManyDifferentFieldsType`, without
/// `entity`, `hidden` and the `constraints` option.
struct FormWithManyDifferentFieldsType;

impl FormWithManyDifferentFieldsType {
    const CLASS: &'static str =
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
        let fields: Vec<(&str, &str, PhpArray)> = vec![
            ("text", text_type::CLASS, PhpArray::new()),
            ("textarea", textarea_type::CLASS, PhpArray::new()),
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
                "select_multiple",
                choice_type::CLASS,
                php_array! { "choices" => foo_bar(), "multiple" => true },
            ),
            ("checkbox", checkbox_type::CLASS, PhpArray::new()),
            ("checkbox_checked", checkbox_type::CLASS, PhpArray::new()),
            ("file", file_type::CLASS, PhpArray::new()),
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

/// `Tests\Fixtures\Component\FormComponentWithManyDifferentFieldsType`.
struct FormComponentWithManyDifferentFieldsType {
    form_factory: FormFactoryRef,
    initial_data: PhpArray,
    state: FormState,
}

impl ComponentWithFormTrait for FormComponentWithManyDifferentFieldsType {
    fn form_state(&self) -> &FormState {
        &self.state
    }

    fn form_state_mut(&mut self) -> &mut FormState {
        &mut self.state
    }

    fn instantiate_form(&mut self) -> Result<FormRef, Error> {
        Ok(self.form_factory.create_named(
            "form",
            FormWithManyDifferentFieldsType::CLASS,
            Value::Array(self.initial_data.clone()),
            PhpArray::new(),
        )?)
    }
}

/// `self::getContainer()->get('form.factory')`, with the fixture types.
#[fixture]
fn form_factory() -> FormFactoryRef {
    form_registry::register_type(ComplexFieldType::CLASS, || -> FormTypeRef {
        Arc::new(ComplexFieldType)
    });
    form_registry::register_type(FormWithManyDifferentFieldsType::CLASS, || -> FormTypeRef {
        Arc::new(FormWithManyDifferentFieldsType)
    });
    forms::create_form_factory()
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|&v| Value::from(v))))
}

#[rstest]
fn initialize_form_extracts_form_values(form_factory: FormFactoryRef) {
    let mut component = FormComponentWithManyDifferentFieldsType {
        form_factory,
        initial_data: php_array! {
            "choice_multiple" => Value::Array(PhpArray::list([Value::Int(2)])),
            "select_multiple" => Value::Array(PhpArray::list([Value::Int(2)])),
            "checkbox_checked" => true,
        },
        state: FormState::default(),
    };
    component
        .initialize_form(PhpArray::new())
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
        "select_multiple" => list(&["2"]),
        "checkbox" => Value::Null,
        "checkbox_checked" => "1",
        "file" => "",
        "complexType" => Value::Array(php_array! { "sub_field" => "" }),
    });
    let actual = Value::Array(component.state.form_values.clone());
    assert!(expected.identical(&actual), "{actual:?}");
}

#[rstest]
fn form_view_gets_the_data_model_attribute(form_factory: FormFactoryRef) {
    let mut component = FormComponentWithManyDifferentFieldsType {
        form_factory,
        initial_data: PhpArray::new(),
        state: FormState::default(),
    };
    let form_view = component.get_form_view().expect("getFormView()");

    let expected = Value::Array(php_array! { "data-model" => "on(change)|*" });
    assert!(expected.identical(&form_view.var("attr")));
    assert_eq!("form", component.get_form_name().expect("getFormName()"));
}
