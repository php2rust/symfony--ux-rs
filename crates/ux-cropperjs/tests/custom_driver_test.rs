//! An image driver of the program as the service of `driver_service`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the container is shared (Arc), as compiled containers are"
)]

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::{env, fs, process};

use php_value::{PhpArray, Thrown, Value, php_array};
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::extension::ExtensionInterface as _;
use symfony_ux_cropperjs::dependency_injection::cropperjs_extension::CropperjsExtension;
use symfony_ux_cropperjs::dependency_injection::service_objects::{CropperObject, DriverObject};
use symfony_ux_cropperjs::factory::cropper_interface::{self, CropperInterface as _};
use symfony_ux_cropperjs::intervention::image_manager::{DriverInterface, ImageInterface};
use symfony_ux_cropperjs::register_classes;

const DRIVER: &str = "App\\TextDriver";

/// A driver whose image is a text with each change.
#[derive(Debug)]
struct TextDriver;

impl DriverInterface for TextDriver {
    fn class(&self) -> &str {
        DRIVER
    }

    fn decode_binary(&self, binary: &[u8]) -> Result<Box<dyn ImageInterface>, Thrown> {
        let text = String::from_utf8_lossy(binary).into_owned();
        Ok(Box::new(TextImage(text)))
    }
}

#[derive(Debug)]
struct TextImage(String);

impl ImageInterface for TextImage {
    fn width(&self) -> u32 {
        100
    }

    fn height(&self) -> u32 {
        50
    }

    fn crop(&mut self, width: i64, height: i64, x: i64, y: i64) -> Result<(), Thrown> {
        write!(self.0, " crop({width}, {height}, {x}, {y})").unwrap();
        Ok(())
    }

    fn scale_down(&mut self, width: i64, height: i64) -> Result<(), Thrown> {
        write!(self.0, " scaleDown({width}, {height})").unwrap();
        Ok(())
    }

    fn rotate(&mut self, angle: f64) -> Result<(), Thrown> {
        write!(self.0, " rotate({angle})").unwrap();
        Ok(())
    }

    fn encode_using_file_extension(
        &self,
        extension: &str,
        quality: i64,
    ) -> Result<Vec<u8>, Thrown> {
        Ok(format!("{} {extension} {quality}", self.0).into_bytes())
    }
}

#[test]
fn a_crop_uses_the_driver_of_the_program() {
    let mut container = ContainerBuilder::new();
    let config = php_array!["driver_service" => "app.driver"];
    CropperjsExtension::new()
        .load(&[Value::from(config)], &mut container)
        .unwrap();
    let mut registry = (*container.class_registry()).clone();
    register_classes(&mut registry);
    registry.add_class(
        ClassMetadata::class(DRIVER).with_constructor(|_| Ok(DriverObject::value(TextDriver))),
    );
    container.set_class_registry(Arc::new(registry));
    container
        .set_definition("app.driver", Definition::new(Some(DRIVER), PhpArray::new()))
        .unwrap();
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

    let cropper = container
        .lock()
        .unwrap()
        .get(cropper_interface::CLASS, InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let file = env::temp_dir().join(format!("crop_custom_{}", process::id()));
    fs::write(&file, "image").unwrap();
    let mut crop = CropperObject::of(&cropper)
        .unwrap()
        .create_crop(&file.to_string_lossy());
    crop.set_options(r#"{"x":5,"y":6,"width":20,"height":10,"rotate":45}"#)
        .unwrap();
    let thumbnail = crop.get_cropped_thumbnail(8, 9, "webp", 70);
    fs::remove_file(&file).unwrap();
    assert_eq!(
        String::from_utf8(thumbnail.unwrap()).unwrap(),
        "image crop(20, 10, 5, 6) scaleDown(8, 9) rotate(45) webp 70"
    );
}
