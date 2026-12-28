//! Port of tests/Form/CropperTypeTest.php.
//!
//! Upstream: symfony/ux-cropperjs tests/Form/CropperTypeTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::form_type;
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_interface::FormRef;
use symfony_form::form_view::view_object;
use symfony_framework_bundle::test::TestContainer;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_cropperjs::form::cropper_type;
use symfony_ux_cropperjs::intervention::image_manager::{Driver, GD_DRIVER, ImageManager};
use symfony_ux_cropperjs::model::crop::{Crop, CropObject};

use crate::test_kernel::{Use, Which, kernel};

/// `FormFactoryInterface::class`.
const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";

/// `Environment::class`.
const ENVIRONMENT: &str = "Twig\\Environment";

/// Boots a `TwigAppKernel` and builds a form with the `child` field of type
/// `CropperType` and `options`: the container and the form.
fn build_form(child: &str, options: PhpArray) -> (Value, FormRef) {
    let kernel = kernel(Which::Twig, Use::Boot);
    kernel.boot().unwrap();
    let service_container = kernel
        .get_container()
        .unwrap()
        .get("test.service_container", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let container = TestContainer::from_value(&service_container).expect("test container");

    let factory = form_factory_of(
        &container
            .get(FORM_FACTORY_INTERFACE, InvalidBehavior::Exception)
            .unwrap()
            .unwrap_or_default(),
    )
    .expect("form factory");
    let builder = factory
        .create_builder(form_type::CLASS, Value::Null, PhpArray::new())
        .unwrap();
    builder
        .add(
            BuilderChild::Name(child.to_owned()),
            Some(cropper_type::CLASS),
            options,
        )
        .unwrap();
    let form = builder.get_form().unwrap();
    (service_container, form)
}

/// Renders `cropper_form.html.twig` with the view of the form.
fn render(child: &str, options: PhpArray) -> String {
    let (service_container, form) = build_form(child, options);
    let container = TestContainer::from_value(&service_container).expect("test container");

    // $form->createView(): the PHP value holds the view weakly.
    let view = form.create_view(None).unwrap();
    let twig = container
        .get(ENVIRONMENT, InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let rendered = EnvironmentObject::of(&twig)
        .expect("twig")
        .render(
            b"cropper_form.html.twig",
            php_array!["form" => view_object(&view)],
        )
        .unwrap();
    String::from_utf8_lossy(&rendered).into_owned()
}

#[test]
fn testRenderFull() {
    let rendered = render(
        "photo",
        php_array![
            "public_url" => "/public/url.jpg",
            "attr" => php_array!["data-controller" => "mycropper"],
            "cropper_options" => php_array![
                "viewMode" => 1,
                "dragMode" => "move",
            ],
        ],
    );

    assert!(
        rendered.contains("<div id=\"form_photo\" class=\"cropperjs\">"),
        "{rendered}"
    );
    assert!(
        rendered.contains(concat!(
            "<input type=\"hidden\" id=\"form_photo_options\" name=\"form[photo][options]\" ",
            "data-controller=\"mycropper symfony--ux-cropperjs--cropper\" ",
            "data-symfony--ux-cropperjs--cropper-public-url-value=\"/public/url.jpg\" ",
            "data-symfony--ux-cropperjs--cropper-options-value=\"{&quot;viewMode&quot;:1,&quot;dragMode&quot;:&quot;move&quot;}\"",
        )),
        "{rendered}"
    );
}

#[test]
fn testRenderNoOptions() {
    let rendered = render(
        "photo",
        php_array![
            "public_url" => "/public/url.jpg",
            "attr" => php_array!["data-controller" => "mycropper"],
        ],
    );

    assert!(
        rendered.replace(" >", ">").contains(concat!(
            "<input type=\"hidden\" id=\"form_photo_options\" name=\"form[photo][options]\" ",
            "data-controller=\"mycropper symfony--ux-cropperjs--cropper\" ",
            "data-symfony--ux-cropperjs--cropper-public-url-value=\"/public/url.jpg\" ",
            "data-symfony--ux-cropperjs--cropper-options-value=\"[]\"",
        )),
        "{rendered}"
    );
}

/// The form of a crop of `/path/to/image.jpg`, submitted with `options`.
fn submit(options: &str) -> (Value, FormRef) {
    let manager = ImageManager::using_driver(Driver::from_class(GD_DRIVER).unwrap());
    let crop = CropObject::value(Crop::new(manager, "/path/to/image.jpg"));
    let (_, form) = build_form(
        "photo",
        php_array!["public_url" => "/public/url.jpg", "data" => crop.clone()],
    );
    let data = php_array!["photo" => php_array!["options" => options]];
    form.submit(Value::Array(data), true).unwrap();
    (crop, form)
}

#[test]
fn testSubmitValidOptions() {
    let options = r#"{"x":1,"y":2,"width":3,"height":4,"rotate":0}"#;
    let (crop, form) = submit(options);

    assert!(form.is_valid().unwrap());
    assert_eq!(options, CropObject::of(&crop).unwrap().get_options());
}

#[rstest]
#[case(r#""abc""#)]
#[case("{not json")]
#[case(r#"{"width":[1],"height":2}"#)]
fn testSubmitInvalidOptionsIsAFormError(#[case] options: &str) {
    let (_, form) = submit(options);

    assert!(form.is_submitted());
    assert!(!form.is_valid().unwrap());
}
