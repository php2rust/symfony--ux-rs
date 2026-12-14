//! Port of tests/Form/DropzoneTypeTest.php.
//!
//! Upstream: symfony/ux-dropzone tests/Form/DropzoneTypeTest.php

use std::sync::LazyLock;

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::form_type;
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_view::view_object;
use symfony_framework_bundle::test::TestContainer;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_dropzone::form::dropzone_type;

use crate::test_kernel::{Use, Which, kernel};

/// `FormFactoryInterface::class`.
const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";

/// `Environment::class`.
const ENVIRONMENT: &str = "Twig\\Environment";

/// Boots a `TwigAppKernel`, builds a form with the `child` field of type
/// `DropzoneType` and `options`, and renders `dropzone_form.html.twig`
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
            Some(dropzone_type::CLASS),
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
            b"dropzone_form.html.twig",
            php_array!["form" => view_object(&view)],
        )
        .unwrap();
    String::from_utf8_lossy(&rendered).into_owned()
}

/// What PHP renders (`data/dropzone_form.json`, `scripts/record.sh
/// dropzone-form`). Upstream's testRenderForm is n/a: its expected string
/// has no blank lines, but PHP renders those of the form theme.
static RECORDED: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/dropzone_form.json")).expect("data/dropzone_form.json")
});

/// testRenderForm's and testRenderFormMultiple's forms.
fn form(test: &str) -> (&'static str, PhpArray) {
    match test {
        "testRenderForm" => (
            "photo",
            php_array!["attr" => php_array!["data-controller" => "mydropzone"]],
        ),
        _ => ("photos", php_array!["multiple" => true]),
    }
}

#[rstest]
#[case::render_form("testRenderForm")]
#[case::render_form_multiple("testRenderFormMultiple")]
fn the_rendered_form_is_the_one_php_renders(#[case] test: &str) {
    let (child, options) = form(test);

    assert_eq!(
        RECORDED[test].as_str().expect("recorded"),
        render(child, options)
    );
}

#[test]
fn testRenderFormMultiple() {
    let (child, options) = form("testRenderFormMultiple");
    let rendered = render(child, options);

    assert!(rendered.contains("dropzone-container dropzone-container-multiple"));
    assert!(rendered.contains("data-symfony--ux-dropzone--dropzone-multiple-value=\"true\""));
    assert!(rendered.contains("name=\"form[photos][]\""));
    assert!(rendered.contains("multiple=\"multiple\""));
    assert!(rendered.contains(
        "class=\"dropzone-preview-list\" data-symfony--ux-dropzone--dropzone-target=\"previewList\""
    ));
    assert!(rendered.contains("data-symfony--ux-dropzone--dropzone-remove-label-value=\"Remove\""));
}
