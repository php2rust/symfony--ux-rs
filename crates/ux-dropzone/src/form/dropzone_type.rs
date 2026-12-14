//! Port of `Symfony\UX\Dropzone\Form\DropzoneType`: a `FileType` with
//! the `dropzone` block prefix, the `multiple` and `remove_label` view
//! variables, a placeholder by default.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-dropzone src/Form/DropzoneType.php

use std::any::Any;

use php_value::{Key, PhpArray, Thrown, Value, php_array};
use symfony_form::exception::Error;
use symfony_form::extension::core::types::file_type;
use symfony_form::form_interface::FormRef;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_form::form_view::FormViewRef;
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::Error as OptionsError;

/// `DropzoneType::class`.
pub const CLASS: &str = "Symfony\\UX\\Dropzone\\Form\\DropzoneType";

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
        view.set_var("multiple", option(options, "multiple"));
        view.set_var("remove_label", option(options, "remove_label"));
        Ok(())
    }

    /// `configureOptions($resolver)`.
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                (
                    "attr",
                    Value::Array(php_array!["placeholder" => "Drag and drop or browse"]),
                ),
                ("remove_label", Value::from("Remove")),
            ])
            .map_err(|e| options_error(&e))?;

        resolver
            .set_allowed_types("remove_label", "string")
            .map_err(|e| options_error(&e))?;
        Ok(())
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
