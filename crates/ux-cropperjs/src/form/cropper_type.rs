//! Port of `Symfony\UX\Cropperjs\Form\CropperType`.
//!
//! A compound form of one hidden `options` field, which carries the Stimulus controller,
//! the image's public URL and the cropper.js options; its data is a
//! `Crop`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-cropperjs src/Form/CropperType.php

use std::any::Any;

use php_value::json::encode;
use php_value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use php_value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use symfony_form::callable::Callable;
use symfony_form::exception::Error;
use symfony_form::extension::core::types::hidden_type;
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use symfony_form::form_interface::FormRef;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_form::form_view::FormViewRef;
use symfony_form::php;
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::Error as OptionsError;
use symfony_type_info::class_table;

use crate::model::crop;

/// `CropperType::class`.
pub const CLASS: &str = "Symfony\\UX\\Cropperjs\\Form\\CropperType";

/// `class CropperType extends AbstractType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct CropperType;

/// `$options[$name]`, `null` when missing.
fn option(options: &PhpArray, name: &str) -> Value {
    options
        .get(&Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `$array[$key] ?? ''`, as a string.
fn string_or_empty(array: &Value, key: &str) -> Result<PhpString, Error> {
    let value = array
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or_else(|| Value::from(""));
    value
        .to_php_string_or_stringable()
        .ok_or_else(|| Error::php(Thrown::new("Error", "Array to string conversion", 0)))
}

/// The `setter` of the `options` field: `$crop->setOptions((string)
/// $options)`, whose exception is an error of the form.
fn set_options(arguments: &[Value]) -> Result<Value, Error> {
    let options = arguments
        .get(1)
        .and_then(Value::to_php_string)
        .unwrap_or_default();
    let result = arguments
        .first()
        .and_then(Value::as_object)
        .and_then(|crop| crop.call_method("setOptions", &[Value::from(options)]));
    match result {
        Some(Err(e)) if e.class == "InvalidArgumentException" => {
            let e = Error::php(e);
            Err(Error::transformation_failed(e.message.clone()).with_previous(e))
        }
        Some(result) => result.map_err(Error::php),
        None => Ok(Value::Null),
    }
}

/// `trim($string)`.
fn trim(string: &[u8]) -> Value {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0B');
    let start = string
        .iter()
        .position(|b| !is_space(b))
        .unwrap_or(string.len());
    let end = string
        .iter()
        .rposition(|b| !is_space(b))
        .map_or(start, |end| end + 1);
    Value::string(&string[start..end])
}

/// `trim($prefix.$suffix)`.
fn trim_concat(prefix: &PhpString, suffix: &str) -> Value {
    let mut bytes = prefix.as_bytes().to_vec();
    bytes.extend_from_slice(suffix.as_bytes());
    trim(&bytes)
}

/// An options-resolver exception, as the form throws it.
fn options_error(error: &OptionsError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

impl FormTypeInterface for CropperType {
    fn class(&self) -> &'static str {
        CLASS
    }

    /// `buildForm($builder, $options)`.
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let data_controller = string_or_empty(&option(options, "attr"), "data-controller")?;
        // json_encode() is false on failure.
        let cropper_options = encode(&option(options, "cropper_options"), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .map_or(Value::Bool(false), Value::from);
        builder.add(
            BuilderChild::from("options"),
            Some(hidden_type::CLASS),
            php_array![
                "error_bubbling" => true,
                "setter" => Callable::new(set_options).to_value(),
                "attr" => php_array![
                    "data-controller" => trim_concat(&data_controller, " symfony--ux-cropperjs--cropper"),
                    "data-symfony--ux-cropperjs--cropper-public-url-value" => option(options, "public_url"),
                    "data-symfony--ux-cropperjs--cropper-options-value" => cropper_options,
                ],
            ],
        )?;
        Ok(())
    }

    /// `buildView($view, $form, $options)`.
    fn build_view(
        &self,
        view: &FormViewRef,
        _form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        let attr = view.var("attr");
        let class = string_or_empty(&attr, "class")?;
        let mut attr = attr.as_array().cloned().unwrap_or_default();
        attr.insert(Key::from("class"), trim_concat(&class, " cropperjs"));

        // Remove data-controller attribute as it's already on the child input
        let data_controller = Key::from("data-controller");
        if attr.get(&data_controller).is_some_and(|v| !v.is_null()) {
            attr.remove(&data_controller);
        }
        view.set_var("attr", Value::Array(attr));
        Ok(())
    }

    /// `configureOptions($resolver)`.
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_required("public_url")
            .map_err(|e| options_error(&e))?;
        resolver
            .set_allowed_types("public_url", "string")
            .map_err(|e| options_error(&e))?;
        resolver
            .set_default("cropper_options", Value::Array(PhpArray::new()))
            .map_err(|e| options_error(&e))?;

        // Crop::class: the autoloader declares the class, which the
        // form's `class_exists($dataClass)` and the validator see.
        php::declare_class(crop::CLASS);
        class_table::declare_class(crop_class());
        resolver
            .set_defaults([
                ("label", Value::from(false)),
                ("data_class", Value::from(crop::CLASS)),
            ])
            .map_err(|e| options_error(&e))?;
        Ok(())
    }

    /// `getBlockPrefix()`.
    fn get_block_prefix(&self) -> String {
        "cropper".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `new \ReflectionClass(Crop::class)`: its public methods, which the form
/// component's property accessor looks for.
fn crop_class() -> ClassInfo {
    let method = |name: &str, parameters: &[&str]| {
        let mut method = MethodInfo::new(name);
        method.parameters = parameters
            .iter()
            .map(|name| ParameterInfo::new(name))
            .collect();
        method
    };
    let mut class = ClassInfo::new(crop::CLASS);
    class.methods = vec![
        method("__construct", &["imageManager", "filename"]),
        method("getOptions", &[]),
        method("setOptions", &["options"]),
        method("setDefaultOptions", &["options"]),
        method("setCroppedMaxSize", &["maxWidth", "maxHeight"]),
        method("getCroppedImage", &["format", "quality"]),
        method(
            "getCroppedThumbnail",
            &["maxWidth", "maxHeight", "format", "quality"],
        ),
    ];
    class
}
