//! The objects of the bundle's run-time services and their constructors.
//!
//! `form.cropper` (the [`CropperType`] form type), `cropper.image_manager`
//! (`ImageManager::usingDriver()`, a static factory) and `cropper` (the
//! [`Cropper`] factory, `CropperInterface`). The service of
//! `cropperjs.driver_service` is a [`DriverObject`]: the GD driver class, or
//! a class of the program, whose constructor gives [`DriverObject::value()`]
//! of its driver.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "symfony-form shares its form types, and image managers their driver (Arc)"
)]

use std::sync::Arc;

use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_form::dependency_injection::services::form_type_value;

use crate::factory::cropper::{self, Cropper};
use crate::factory::cropper_interface;
use crate::form::cropper_type::{self, CropperType};
use crate::intervention::gd::Gd;
use crate::intervention::image_manager::{
    DRIVER_INTERFACE, DriverInterface, GD_DRIVER, IMAGE_MANAGER, INVALID_ARGUMENT_EXCEPTION,
    ImageManager,
};
use crate::model::crop;

/// An image driver service.
#[derive(Debug, Clone)]
pub struct DriverObject(pub Arc<dyn DriverInterface>);

impl DriverObject {
    /// The PHP value of `driver`.
    #[must_use]
    pub fn value(driver: impl DriverInterface + 'static) -> Value {
        Value::Object(new_object(Self(Arc::new(driver))))
    }
}

impl PhpObject for DriverObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class()) || class.eq_ignore_ascii_case(DRIVER_INTERFACE)
    }
}

/// The `cropper.image_manager` service.
#[derive(Debug, Clone)]
pub struct ImageManagerObject(pub ImageManager);

impl ImageManagerObject {
    /// The image manager of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<ImageManager> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| object.0.clone())
    }
}

impl PhpObject for ImageManagerObject {
    fn class(&self) -> &str {
        IMAGE_MANAGER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(IMAGE_MANAGER)
            || class.eq_ignore_ascii_case("Intervention\\Image\\Interfaces\\ImageManagerInterface")
    }
}

/// The `cropper` service.
#[derive(Debug, Clone)]
pub struct CropperObject(pub Cropper);

impl CropperObject {
    /// The cropper of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Cropper> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| object.0.clone())
    }
}

impl PhpObject for CropperObject {
    fn class(&self) -> &str {
        cropper::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![String::from("__construct"), String::from("createCrop")]
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(cropper::CLASS)
            || class.eq_ignore_ascii_case(cropper_interface::CLASS)
    }
}

/// A PHP exception of class `class`, as the container throws it.
fn php_error(class: &str, message: impl Into<String>) -> DiError {
    DiError::new(ErrorKind::Other(class.to_owned()), message)
}

/// `new CropperType()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a class constructor of the container, which can fail"
)]
fn new_cropper_type(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(form_type_value(Arc::new(CropperType)))
}

/// `new Driver()` of the GD driver.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a class constructor of the container, which can fail"
)]
fn new_gd_driver(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(DriverObject::value(Gd))
}

/// `ImageManager::usingDriver($driver)`: a driver class name or a
/// driver service.
fn using_driver(arguments: &PhpArray) -> DiResult<Value> {
    let driver = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("driver")))
        .cloned()
        .unwrap_or_default();
    let image_manager = match &driver {
        Value::Object(object) => match object.downcast_ref::<DriverObject>() {
            Some(driver) => ImageManager::using_driver(Arc::clone(&driver.0)),
            None => {
                return Err(php_error(
                    INVALID_ARGUMENT_EXCEPTION,
                    format!("Argument $driver must be an implementation of {DRIVER_INTERFACE}"),
                ));
            }
        },
        other => {
            let class = other
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            ImageManager::using_driver_class(&class)
                .map_err(|e| php_error(&e.class, e.message.to_string_lossy()))?
        }
    };
    Ok(Value::Object(new_object(ImageManagerObject(image_manager))))
}

/// `new Cropper($imageManager)`.
fn new_cropper(arguments: &PhpArray) -> DiResult<Value> {
    let image_manager = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("imageManager")))
        .and_then(ImageManagerObject::of)
        .ok_or_else(|| {
            php_error(
                "TypeError",
                format!(
                    "{}::__construct(): Argument #1 ($imageManager) must be of type {IMAGE_MANAGER}",
                    cropper::CLASS
                ),
            )
        })?;
    Ok(Value::Object(new_object(CropperObject(Cropper::new(
        image_manager,
    )))))
}

/// The class of `registry` named `class`, or a new one.
fn class(registry: &ClassRegistry, class: &str) -> ClassMetadata {
    registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
}

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let cropper_type = class(registry, cropper_type::CLASS).with_constructor(new_cropper_type);
    registry.add_class(cropper_type);

    let mut image_manager = class(registry, IMAGE_MANAGER);
    image_manager.methods.retain(|m| m.name != "usingDriver");
    let image_manager = image_manager.with_method(
        MethodMetadata::public("usingDriver")
            .with_static(true)
            .with_parameters(vec![ParameterMetadata::new(
                "driver",
                Some("Intervention\\Image\\Interfaces\\DriverInterface|string"),
            )])
            .with_return_type("Intervention\\Image\\Interfaces\\ImageManagerInterface")
            .with_implementation(using_driver),
    );
    registry.add_class(image_manager);

    let gd_driver = class(registry, GD_DRIVER).with_constructor(new_gd_driver);
    registry.add_class(gd_driver);

    let cropper = class(registry, cropper::CLASS)
        .with_interfaces(&[cropper_interface::CLASS])
        .with_constructor(new_cropper);
    registry.add_class(cropper);

    if registry.class(cropper_interface::CLASS).is_none() {
        registry.add_class(ClassMetadata::interface(cropper_interface::CLASS));
    }
    if registry.class(crop::CLASS).is_none() {
        registry.add_class(ClassMetadata::class(crop::CLASS));
    }
}
