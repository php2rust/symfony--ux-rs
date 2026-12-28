//! Port of `Symfony\UX\Dropzone\Form\DropzoneType`.
//!
//! It is a `FileType` with the `dropzone` block prefix, the texts of the drop zone (placeholder,
//! remove label, messages for refused files) and the maximum number of
//! files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-dropzone src/Form/DropzoneType.php

#![expect(
    clippy::disallowed_types,
    reason = "constraints are shared (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::sync::Arc;

use php_value::string::trim;
use php_value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_form::exception::Error;
use symfony_form::extension::core::types::file_type;
use symfony_form::form_interface::FormRef;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_form::form_view::FormViewRef;
use symfony_options_resolver::exception::{Class as OptionsErrorClass, Error as OptionsError};
use symfony_options_resolver::{AllowedValue, DefaultValue, OptionClosure, OptionsResolver};
use symfony_validator::constraints::count::{Count, CountOptions};
use symfony_validator::validator::ConstraintObject;

/// `DropzoneType::class`.
pub const CLASS: &str = "Symfony\\UX\\Dropzone\\Form\\DropzoneType";

/// `DropzoneType::CONTROLLER`.
const CONTROLLER: &str = "symfony--ux-dropzone--dropzone";

/// `TranslatableInterface::class`.
const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";

/// `class DropzoneType extends AbstractType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DropzoneType;

/// `$options[$name]`, `null` when missing.
fn option(options: &PhpArray, name: &str) -> Value {
    options
        .get(&Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// An options-resolver exception, as the form throws it.
fn options_error(error: &OptionsError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// `true !== $value`: a text option is a text, or `false` for none.
fn not_true() -> AllowedValue {
    AllowedValue::closure(|value| Ok(*value != Value::Bool(true)))
}

/// `configureOptions($resolver)`.
fn configure_options(resolver: &OptionsResolver) -> Result<(), OptionsError> {
    resolver.set_defaults([
        // The default text used to be the default of the "attr" option,
        // which a custom "attr" replaces
        ("placeholder", DefaultValue::lazy(default_placeholder)),
        ("remove_label", DefaultValue::from("Remove")),
        ("max_files", DefaultValue::from(Value::Null)),
        (
            "accept_message",
            DefaultValue::from("File type not accepted: %files%"),
        ),
        (
            "max_files_message",
            DefaultValue::from("Too many files, not added: %files%"),
        ),
    ])?;
    resolver.set_allowed_types("remove_label", "string")?;
    for option in ["placeholder", "accept_message", "max_files_message"] {
        resolver.set_allowed_types(option, ["string", "bool", TRANSLATABLE_INTERFACE])?;
        resolver.set_allowed_values(option, not_true())?;
    }
    resolver.add_normalizer(
        "attr",
        OptionClosure::new(|_, attr| {
            if let Value::Array(attr) = &attr
                && attr
                    .get(&Key::from("placeholder"))
                    .is_some_and(|placeholder| !placeholder.is_null())
            {
                trigger_deprecation(
                    b"symfony/ux-dropzone",
                    b"3.7",
                    format!("Passing the placeholder in the \"attr\" option of \"{CLASS}\" is deprecated, use the \"placeholder\" option instead.").as_bytes(),
                );
            }
            Ok(attr)
        }),
        false,
    )?;
    resolver.set_allowed_types("max_files", ["null", "int"])?;
    resolver.set_allowed_values(
        "max_files",
        AllowedValue::closure(|max_files| {
            Ok(match *max_files {
                Value::Int(max_files) => max_files > 0,
                _ => true,
            })
        }),
    )?;
    resolver.set_normalizer(
        "max_files",
        OptionClosure::new(|options, max_files| {
            if !max_files.is_null() && !options.offset_get("multiple")?.is_truthy() {
                return Err(OptionsError::new(
                    OptionsErrorClass::InvalidOptions,
                    "The \"max_files\" option requires the \"multiple\" option.",
                ));
            }
            Ok(max_files)
        }),
    )?;

    // The "constraints" option only exists when the validator extension is
    // registered
    if resolver.is_defined("constraints") {
        resolver.add_normalizer("constraints", OptionClosure::new(add_count), false)?;
    }
    Ok(())
}

/// The default of the `placeholder` option.
fn default_placeholder(options: &OptionsResolver) -> Result<Value, OptionsError> {
    Ok(match options.offset_get("attr")? {
        Value::Array(attr) if attr.is_empty() => Value::from("Drag and drop or browse"),
        Value::Array(attr) => attr
            .get(&Key::from("placeholder"))
            .filter(|placeholder| !placeholder.is_null())
            .cloned()
            .unwrap_or(Value::Bool(false)),
        _ => Value::Bool(false),
    })
}

/// The normalizer of `constraints`: `max_files` adds a `Count`.
fn add_count(options: &OptionsResolver, constraints: Value) -> Result<Value, OptionsError> {
    let Value::Int(max_files) = options.offset_get("max_files")? else {
        return Ok(constraints);
    };
    let count = Count::new(CountOptions {
        max: Some(max_files),
        ..CountOptions::default()
    })
    .map_err(|e| OptionsError::new(OptionsErrorClass::InvalidOptions, e.to_thrown().message))?;
    // [...$constraints, new Count(max: $options['max_files'])]
    let mut list = match constraints {
        Value::Array(constraints) => constraints,
        _ => PhpArray::new(),
    };
    list.push(ConstraintObject::value(Arc::new(count)))
        .map_err(|e| OptionsError::new(OptionsErrorClass::InvalidOptions, e.to_string()))?;
    Ok(Value::Array(list))
}

impl FormTypeInterface for DropzoneType {
    fn class(&self) -> &'static str {
        CLASS
    }

    /// `buildView($view, $form, $options)`.
    fn build_view(
        &self,
        view: &FormViewRef,
        _form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let multiple = option(options, "multiple");
        let max_files = option(options, "max_files");
        let placeholder = option(options, "placeholder");
        let is_multiple = multiple.is_truthy();
        for name in [
            "multiple",
            "remove_label",
            "max_files",
            "placeholder",
            "accept_message",
            "max_files_message",
        ] {
            view.set_var(name, option(options, name));
        }

        let mut attr = match view.var("attr") {
            Value::Array(attr) => attr,
            _ => PhpArray::new(),
        };
        let mut controllers = attr
            .get(&Key::from("data-controller"))
            .and_then(Value::to_php_string)
            .map_or_default(|controllers| controllers.as_bytes().to_vec());
        controllers.push(b' ');
        controllers.extend_from_slice(CONTROLLER.as_bytes());

        let mut container_attr = php_array![
            "class" => if is_multiple {
                "dropzone-container dropzone-container-multiple"
            } else {
                "dropzone-container"
            },
            "data-controller" => PhpString::from(trim(&controllers)),
        ];
        container_attr.insert(
            format!("data-{CONTROLLER}-remove-label-value"),
            option(options, "remove_label"),
        );
        if is_multiple {
            container_attr.insert(
                format!("data-{CONTROLLER}-multiple-value"),
                Value::from("true"),
            );
            if let Some(max_files) = max_files.to_php_string().filter(|_| !max_files.is_null()) {
                container_attr.insert(
                    format!("data-{CONTROLLER}-max-files-value"),
                    Value::String(max_files),
                );
            }
        }
        view.set_var("container_attr", Value::Array(container_attr));

        // Also in "attr", where themes copied from older versions read it
        attr.remove(&Key::from("placeholder"));
        if placeholder != Value::Bool(false) {
            attr.insert("placeholder", placeholder);
        }
        view.set_var("attr", Value::Array(attr));
        Ok(())
    }

    /// `configureOptions($resolver)`.
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        configure_options(resolver).map_err(|e| options_error(&e))
    }

    /// `getParent()`.
    fn get_parent(&self) -> Option<String> {
        Some(file_type::CLASS.to_owned())
    }

    /// `getBlockPrefix()`.
    fn get_block_prefix(&self) -> String {
        "dropzone".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
