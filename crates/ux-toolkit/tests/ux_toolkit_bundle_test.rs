//! Port of tests/UXToolkitBundleTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/UXToolkitBundleTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps its kernel and the one-at-a-time lock until the test ends, when PHPUnit's tearDown() runs"
)]

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Processor;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_ux_toolkit::dependency_injection::service_objects::ComponentDocParserObject;
use symfony_ux_toolkit::ux_toolkit_bundle::{CLASS as UX_TOOLKIT_BUNDLE, UxToolkitBundle};

use crate::kernel_case::Case;

const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\UXToolkitBundleTest";

#[test]
fn testBundleBuildsSuccessfully() {
    let case = Case::new(CLASS);
    let kernel = case.boot();

    let bundles = kernel.get_bundles();
    let (_, bundle) = bundles
        .iter()
        .find(|(name, _)| name == "UXToolkitBundle")
        .expect("UXToolkitBundle");
    assert_eq!(UX_TOOLKIT_BUNDLE, bundle.class());
}

#[test]
fn testComponentDocParserIsRegisteredAsAPublicService() {
    let case = Case::new(CLASS);
    case.boot();

    let service = case.get("ux_toolkit.component.component_doc_parser");
    assert!(ComponentDocParserObject::parser(&service).is_ok());
}

#[test]
fn testToolkitTemplateNamespaceResolves() {
    let case = Case::new(CLASS);
    case.boot();

    let twig = case.twig().environment().unwrap();

    assert!(
        twig.loader()
            .expect("a loader")
            .exists(b"@UXToolkit/markdown/alert.html.twig")
    );
}

#[test]
fn testTheLastConfiguredPreviewKitsReplaceThePreviousOnes() {
    let configuration = UxToolkitBundle::bundle()
        .get_container_extension()
        .unwrap()
        .expect("an extension")
        .get_configuration(&[], &ContainerBuilder::new())
        .unwrap();

    let config = Processor::new()
        .process_configuration(
            configuration.as_ref(),
            &php_array![
                0 => php_array!["preview" => php_array!["kits" => php_array![0 => "shadcn"]]],
                1 => php_array!["preview" => php_array!["kits" => php_array![0 => "shadcn", 1 => "common"]]],
            ],
        )
        .unwrap();

    let preview = config
        .get(&Key::from("preview"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_else(PhpArray::new);
    assert_eq!(
        Some(&Value::Array(php_array![0 => "shadcn", 1 => "common"])),
        preview.get(&Key::from("kits"))
    );
}
