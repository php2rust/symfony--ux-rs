//! Port of tests/DependencyInjection/CropperjsExtensionTest.php.
//!
//! The port has intervention/image 4 (driver classes), without
//! intervention/image-driver-vips: the `testLegacy*` tests, which
//! upstream skips there, are n/a.
//!
//! Upstream: symfony/ux-cropperjs tests/DependencyInjection/CropperjsExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container is shared (Arc), as compiled containers are"
)]

use std::sync::{Arc, Mutex};

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::reference::Reference;
use symfony_ux_cropperjs::dependency_injection::cropperjs_extension::CropperjsExtension;
use symfony_ux_cropperjs::factory::cropper_interface;
use symfony_ux_cropperjs::intervention::image_manager::{GD_DRIVER, IMAGE_MANAGER, IMAGICK_DRIVER};
use symfony_ux_cropperjs::intervention::intervention_image::InterventionImage;
use symfony_ux_cropperjs::register_classes;

/// `loadContainer($config)`.
fn load_container(config: PhpArray) -> symfony_dependency_injection::Result<ContainerBuilder> {
    let mut container = ContainerBuilder::new();
    let extension = CropperjsExtension::new();
    extension.load(&[Value::from(config)], &mut container)?;

    Ok(container)
}

/// `$container->get($id)`.
fn get(container: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Value {
    let service = container
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap();
    service.unwrap_or_default()
}

/// `assertInstanceOf($class, $value)`.
fn instance_of(value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.instance_of(class))
}

/// `skipUnlessDriverClasses()`: never skips.
fn skip_unless_driver_classes() {
    assert!(InterventionImage::supports_driver_classes());
}

#[test]
fn testImageManagerUsesGdDriverByDefault() {
    skip_unless_driver_classes();

    let definition = load_container(PhpArray::new())
        .unwrap()
        .get_definition("cropper.image_manager")
        .unwrap();

    let factory_method = if InterventionImage::V4 == InterventionImage::major() {
        "usingDriver"
    } else {
        "withDriver"
    };
    assert!(
        Value::Array(PhpArray::list([
            Value::from(IMAGE_MANAGER),
            Value::from(factory_method)
        ]))
        .identical(&definition.factory())
    );
    assert!(
        Value::Array(PhpArray::list([Value::from(GD_DRIVER)]))
            .identical(&Value::Array(definition.arguments()))
    );
}

#[test]
fn testImageManagerUsesImagickDriver() {
    skip_unless_driver_classes();

    let definition = load_container(php_array!["driver" => "imagick"])
        .unwrap()
        .get_definition("cropper.image_manager")
        .unwrap();

    assert!(
        Value::Array(PhpArray::list([Value::from(IMAGICK_DRIVER)]))
            .identical(&Value::Array(definition.arguments()))
    );
}

#[test]
fn testCustomDriverServiceTakesPrecedenceOverDriver() {
    skip_unless_driver_classes();

    let definition = load_container(php_array![
        "driver" => "imagick",
        "driver_service" => "app.custom_driver",
    ])
    .unwrap()
    .get_definition("cropper.image_manager")
    .unwrap();

    let arguments = definition.arguments();
    let argument = arguments.get(&Key::Int(0)).unwrap();
    let reference = Reference::from_value(argument).expect("a Reference");
    assert_eq!("app.custom_driver", reference.id());
}

#[test]
fn testVipsDriverThrowsWhenDriverPackageNotInstalled() {
    skip_unless_driver_classes();

    // class_exists(VipsDriver::class) is false.
    let error = load_container(php_array!["driver" => "vips"]).unwrap_err();

    assert!(error.instance_of("LogicException"));
    assert!(error.message().contains("intervention/image-driver-vips"));
}

#[test]
fn testConfiguredImageManagerCanBeInstantiated() {
    let mut container = load_container(PhpArray::new()).unwrap();
    let mut registry = (*container.class_registry()).clone();
    register_classes(&mut registry);
    container.set_class_registry(Arc::new(registry));
    container
        .get_definition("cropper.image_manager")
        .unwrap()
        .set_public(true);
    container
        .get_alias(cropper_interface::CLASS)
        .unwrap()
        .set_public(true);
    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    assert!(instance_of(
        &get(&container, "cropper.image_manager"),
        IMAGE_MANAGER
    ));
    assert!(instance_of(
        &get(&container, cropper_interface::CLASS),
        cropper_interface::CLASS
    ));
}
