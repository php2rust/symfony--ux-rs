//! Port of tests/Form/CropperTypeTest.php.
//!
//! Upstream: symfony/ux-cropperjs tests/Form/CropperTypeTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::form_type;
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_view::view_object;
use symfony_framework_bundle::test::TestContainer;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_cropperjs::form::cropper_type;

use crate::test_kernel::{Use, Which, kernel};

/// `FormFactoryInterface::class`.
const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";

/// `Environment::class`.
const ENVIRONMENT: &str = "Twig\\Environment";

/// Boots a `TwigAppKernel`, builds a form with the `child` field of type
/// `CropperType` and `options`, and renders `cropper_form.html.twig`
/// with its view.
fn render(child: &str, options: PhpArray) -> String {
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
