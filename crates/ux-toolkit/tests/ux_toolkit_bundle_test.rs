//! Port of tests/UXToolkitBundleTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/UXToolkitBundleTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares its class registry (Arc)"
)]
#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps its kernel and the one-at-a-time lock until the test ends, when PHPUnit's tearDown() runs"
)]

use std::env;
use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::Processor;
use symfony_config::definition::exception::{Class, Error as ConfigError};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_ux_toolkit::dependency_injection::service_objects::{
    ComponentDocParserObject, InstallationDirectoriesObject, register_classes,
};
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

/// `processConfiguration($configs)`.
fn process_configuration(configs: &PhpArray) -> Result<PhpArray, ConfigError> {
    let configuration = UxToolkitBundle::bundle()
        .get_container_extension()
        .unwrap()
        .expect("an extension")
        .get_configuration(&[], &ContainerBuilder::new())
        .unwrap();
    Processor::new().process_configuration(configuration.as_ref(), configs)
}

/// `['dir' => $dir, 'subdirectory' => $subdirectory]`.
fn directory(dir: &str, subdirectory: Option<&str>) -> Value {
    Value::Array(php_array![
        "dir" => dir,
        "subdirectory" => subdirectory.map_or(Value::Null, Value::from),
    ])
}

#[test]
fn testInstallationDirectoriesDefaultToTheConventionalLayout() {
    let config = process_configuration(&PhpArray::new()).unwrap();

    assert_eq!(
        config.get(&Key::from("components")),
        Some(&directory("templates/components", None))
    );
    assert_eq!(
        config.get(&Key::from("controllers")),
        Some(&directory("assets/controllers", None))
    );
}

#[test]
fn testInstallationDirectoriesAreGivenToTheInstallCommand() {
    let mut classes = ClassRegistry::new();
    register_classes(&mut classes);
    let mut parameters = PhpArray::new();
    parameters.insert(Key::from("kernel.environment"), Value::from("test"));
    parameters.insert(
        Key::from("kernel.build_dir"),
        Value::from(env::temp_dir().to_str().unwrap()),
    );
    let mut builder = ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    builder.set_class_registry(Arc::new(classes));
    UxToolkitBundle::bundle()
        .get_container_extension()
        .unwrap()
        .expect("an extension")
        .load(
            &[Value::Array(php_array![
                "components" => php_array!["subdirectory" => "ui"],
                "controllers" => php_array!["dir" => "assets/js/controllers", "subdirectory" => "ui"],
            ])],
            &mut builder,
        )
        .unwrap();

    let argument = builder
        .get_definition(".ux_toolkit.command.install")
        .unwrap()
        .argument(2)
        .unwrap();
    let argument = builder
        .get_parameter_bag()
        .resolve_value(&argument, &[])
        .unwrap();
    let service = builder.resolve_services(&argument).unwrap();

    let directories = InstallationDirectoriesObject::of(&service).unwrap();
    assert_eq!(
        directories
            .resolve("%COMPONENTS_DIR%/Button.html.twig")
            .unwrap(),
        "templates/components/ui/Button.html.twig"
    );
    assert_eq!(
        directories
            .resolve("%CONTROLLERS_DIR%/dialog_controller.js")
            .unwrap(),
        "assets/js/controllers/ui/dialog_controller.js"
    );
    assert_eq!(directories.get_component_name_prefix(), "ui:");
    assert_eq!(directories.get_stimulus_identifier_prefix(), "ui--");
}

#[rstest]
#[case::empty_directory("controllers", "dir", "")]
#[case::directory_escaping_the_project("components", "dir", "../../../../etc")]
#[case::directory_escaping_the_project_halfway("controllers", "dir", "assets/../../../etc")]
#[case::directory_escaping_with_backslashes("controllers", "dir", r"..\..\etc")]
#[case::project_directory("components", "dir", ".")]
#[case::absolute_directory("controllers", "dir", "/etc")]
#[case::windows_absolute_directory("components", "dir", r"C:\Windows")]
#[case::network_share_directory("controllers", "dir", r"\\server\share")]
#[case::stream_wrapper_directory("components", "dir", "phar://templates")]
#[case::null_byte_in_directory("controllers", "dir", "assets\0")]
#[case::empty_subdirectory("components", "subdirectory", "")]
#[case::subdirectory_escaping_its_directory("components", "subdirectory", "../../../../etc")]
#[case::subdirectory_escaping_with_backslashes("controllers", "subdirectory", r"..\..\etc")]
#[case::absolute_subdirectory("components", "subdirectory", "/etc")]
#[case::current_directory_as_subdirectory("controllers", "subdirectory", ".")]
#[case::stream_wrapper_subdirectory("controllers", "subdirectory", "php://filter/resource=ui")]
#[case::subdirectory_with_a_space("components", "subdirectory", "my ui")]
fn testInvalidInstallationDirectoriesAreRejected(
    #[case] node: &str,
    #[case] option: &str,
    #[case] value: &str,
) {
    let error =
        process_configuration(&php_array![php_array![node => php_array![option => value]],])
            .unwrap_err();

    assert_eq!(*error.class(), Class::InvalidConfiguration);
    let path = format!("path \"ux_toolkit.{node}.{option}\"");
    let message = String::from_utf8_lossy(error.get_message());
    assert!(message.contains(&path), "{message}");
}

#[test]
fn testInstallationDirectoriesAreNormalized() {
    let config = process_configuration(&php_array![php_array![
        "components" => php_array!["dir" => "./templates//components/", "subdirectory" => "ui/forms/"],
        "controllers" => php_array!["dir" => "assets/js/./controllers", "subdirectory" => Value::Null],
    ]])
    .unwrap();

    assert_eq!(
        config.get(&Key::from("components")),
        Some(&directory("templates/components", Some("ui/forms")))
    );
    assert_eq!(
        config.get(&Key::from("controllers")),
        Some(&directory("assets/js/controllers", None))
    );
}

/// `ux:install` runs from the container, with the configured directories.
#[test]
fn installCommandIsAService() {
    let case = Case::new(CLASS);
    case.boot();

    let command =
        SharedCommand::from_value(&case.get(".ux_toolkit.command.install")).expect("a command");

    assert_eq!(command.name().as_deref(), Some("ux:install"));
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
