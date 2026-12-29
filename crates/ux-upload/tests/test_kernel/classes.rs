//! The classes that PHP declared, with their Rust constructors.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_asset_mapper::dependency_injection::register_classes as asset_mapper_classes;
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::loader_object::LoaderObject;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::kernel::file_locator;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_form::dependency_injection::register_classes as form_classes;
use symfony_form::dependency_injection::services::form_type_extension_value;
use symfony_form::extension::validator::types::upload_validator_extension::UploadValidatorExtension;
use symfony_framework_bundle::{clock_services, http_services, request_services, test};
use symfony_http_kernel::log;
use symfony_property_access::dependency_injection::register_classes as property_access_classes;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_routing::loader::php_file_loader::PhpFileLoader;
use symfony_stimulus_bundle::dependency_injection::service_objects::register_classes as stimulus_classes;
use symfony_translation::dependency_injection::register_classes as translation_classes;
use symfony_translation_contracts::translator_object::TranslatorObject;
use symfony_twig_bundle::register_classes as twig_bundle_classes;
use symfony_ux_upload::config::{ROUTES_PHP, routes_php};
use symfony_ux_upload::dependency_injection::service_objects;
use symfony_validator::dependency_injection::register_classes as validator_classes;

use super::files::{DATA, ROOT};
use crate::fixtures::request_header_upload_context_resolver;
use crate::helpers::filesystem::LocalFilesystem;
use crate::helpers::text;

const ROUTING_PHP_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";
/// The anonymous kernel classes of the bundle tests.
pub const ANONYMOUS_KERNEL: &str =
    "Symfony\\Component\\HttpKernel\\Kernel@anonymous\0/tests/kernel.php:1$0";
/// A filesystem service on a local directory.
pub const FILESYSTEM: &str = "App\\LocalFilesystem";
const ASSET_MAPPER_COMPILER: &str = "Symfony\\Component\\AssetMapper\\AssetMapperCompiler";
const FORM_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\FormExtension";

/// The form classes that take a translator, and the position of that
/// argument.
const FORM_TRANSLATOR_ARGUMENTS: [(&str, i64); 7] = [
    ("Extension\\Core\\Type\\ChoiceType", 1),
    ("Extension\\Core\\Type\\FileType", 0),
    ("Extension\\Core\\Type\\ColorType", 0),
    ("Extension\\Core\\Type\\TransformationFailureExtension", 0),
    ("Extension\\Csrf\\Type\\FormTypeCsrfExtension", 3),
    ("Extension\\Validator\\ViolationMapper\\ViolationMapper", 1),
    ("Extension\\Validator\\Type\\FormTypeValidatorExtension", 3),
];

/// The recorded classes, without those of the namespaces `hidden`.
pub fn classes(hidden: &[&str]) -> ClassRegistry {
    let mut implementations = symfony_framework_bundle::run_time_classes();
    let registry = &mut implementations;
    env_var_classes::register_classes(registry);
    service_locator::register_classes(registry);
    services_resetter::register_classes(registry);
    logger_object::register_classes(registry);
    config_run_time::register_classes(registry);
    container_bag_object::register_classes(registry);
    file_locator::register_classes(registry);
    log::register_classes(registry);
    test::register_classes(registry);
    http_services::register_classes(registry);
    request_services::register_classes(registry);
    clock_services::register_classes(registry);
    form_classes(registry);
    translation_classes(registry);
    validator_classes(registry);
    property_info_classes(registry);
    property_access_classes(registry);
    asset_mapper_classes(registry);
    twig_bundle_classes(registry);
    stimulus_classes(registry);
    service_objects::register_classes(registry);
    request_header_upload_context_resolver::register(registry);
    with_constructor(registry, ROUTING_PHP_FILE_LOADER, routing_php_file_loader);
    with_constructor(
        registry,
        UploadValidatorExtension::CLASS,
        upload_validator_extension,
    );
    with_constructor(registry, FILESYSTEM, filesystem);
    form_without_translator(registry);
    asset_mapper_without_compilers(registry);

    let mut classes = DATA["classes"].clone();
    if !hidden.is_empty() {
        classes.as_array_mut().expect("classes").retain(|class| {
            let name = class["name"].as_str().expect("name");
            !hidden.iter().any(|namespace| name.starts_with(namespace))
        });
    }
    let mut registry = recorded_classes::registry(&classes, &ROOT);
    registry.adopt_implementations(&implementations);
    registry.adopt_implementations(&symfony_security_bundle::run_time_classes());
    let mut kernel = ClassMetadata::class(ANONYMOUS_KERNEL);
    kernel.parent = Some("Symfony\\Component\\HttpKernel\\Kernel".to_owned());
    registry.add_class(kernel);
    // league/flysystem was not there for the recording.
    for name in [service_objects::FLYSYSTEM_STORAGE, FILESYSTEM] {
        registry.add_class((*implementations.class(name).expect("a class")).clone());
    }
    // twig-bridge embeds the form themes, which are next to this class.
    if let Some(class) = registry.class(FORM_EXTENSION) {
        let class = ClassMetadata::clone(&class)
            .with_file("vendor://symfony/twig-bridge/Extension/FormExtension.php");
        registry.add_class(class);
    }
    registry
}

fn with_constructor(
    registry: &mut ClassRegistry,
    name: &str,
    constructor: impl Fn(&PhpArray) -> Value + Send + Sync + 'static,
) {
    let class = registry
        .class(name)
        .map_or_else(|| ClassMetadata::class(name), |class| (*class).clone());
    registry.add_class(class.with_constructor(move |arguments| Ok(constructor(arguments))));
}

/// `new Filesystem(new LocalFilesystemAdapter($directory))`.
fn filesystem(arguments: &PhpArray) -> Value {
    let filesystem = LocalFilesystem(text(arguments.get(&Key::Int(0))).into());
    service_objects::filesystem_value(FILESYSTEM, Arc::new(filesystem))
}

/// `new PhpFileLoader($locator, $env)` of the router, which knows the port
/// of `config/routes.php`.
fn routing_php_file_loader(arguments: &PhpArray) -> Value {
    let locator = arguments
        .get(&Key::Int(0))
        .and_then(FileLocatorObject::of)
        .expect("a file locator");
    let env = arguments
        .get(&Key::Int(1))
        .and_then(Value::to_php_string)
        .map(|env| env.to_string_lossy().into_owned());
    let loader = PhpFileLoader::new(locator, env.as_deref());
    loader.register(&format!("vendor://{ROUTES_PHP}"), routes_php());
    LoaderObject::value(loader)
}

/// `new UploadValidatorExtension($translator, $translationDomain)`:
/// symfony-rs has the class, but no constructor for the container.
fn upload_validator_extension(arguments: &PhpArray) -> Value {
    let translator = arguments
        .get(&Key::Int(0))
        .and_then(TranslatorObject::of)
        .expect("a translator");
    let domain = arguments
        .get(&Key::Int(1))
        .and_then(Value::to_php_string)
        .map(|domain| domain.to_string_lossy().into_owned());
    let extension = UploadValidatorExtension::new(translator, domain);
    form_type_extension_value(Arc::new(extension))
}

/// The form classes with a `null` translator: symfony-rs refuses one for
/// them. They translate only their messages, and the English texts are the
/// same.
fn form_without_translator(registry: &mut ClassRegistry) {
    for (name, position) in FORM_TRANSLATOR_ARGUMENTS {
        let name = format!("Symfony\\Component\\Form\\{name}");
        replace_argument(registry, &name, position, Value::Null);
    }
}

/// An asset mapper that compiles no asset: symfony-rs creates the compilers
/// with the asset mapper, and the one of `StimulusBundle` needs the asset
/// mapper (issue 872 of symfony-rs).
fn asset_mapper_without_compilers(registry: &mut ClassRegistry) {
    replace_argument(registry, ASSET_MAPPER_COMPILER, 0, PhpArray::new().into());
}

/// Gives the constructor of `name` another value for the argument at
/// `position`.
fn replace_argument(registry: &mut ClassRegistry, name: &str, position: i64, value: Value) {
    let class = registry.class(name).expect("a class");
    let constructor = class.constructor.clone().expect("a constructor");
    let class = ClassMetadata::clone(&class).with_constructor(move |arguments| {
        let mut arguments = arguments.clone();
        arguments.insert(position, value.clone());
        constructor.call(&arguments)
    });
    registry.add_class(class);
}
