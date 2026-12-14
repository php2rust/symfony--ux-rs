//! Shared setup of the DI tests: `buildContainer()` / `createContainer()`
//! of `ConfigurationTest` and `UXInspectorExtensionTest`.
//!
//! Upstream: symfony/ux-inspector tests/DependencyInjection/ConfigurationTest.php tests/DependencyInjection/UXInspectorExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container takes its class registry as Arc"
)]

use std::env;
use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::exception::Error;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, ParameterBag};
use symfony_ux_inspector::register_classes;
use symfony_ux_inspector::ux_inspector_bundle::UxInspectorBundle;

/// `\dirname(__DIR__, 2)`: the package directory.
pub const PACKAGE_DIR: &str = env!("CARGO_MANIFEST_DIR");

/// `InvalidConfigurationException::class`.
pub const INVALID_CONFIGURATION_EXCEPTION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

/// Builds and compiles a container with the bundle's extension and
/// `$config`, without the optimization and removing passes.
/// `project_dir` is set only by `ConfigurationTest`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "upstream's `$debug` and the one parameter the two tests set differently"
)]
pub fn try_build(
    config: PhpArray,
    debug: bool,
    project_dir: bool,
) -> Result<ContainerBuilder, Error> {
    let mut parameters = php_array![
        "kernel.environment" => "dev",
        "kernel.debug" => debug,
        "kernel.build_dir" => format!("{}/build", env::temp_dir().display()),
    ];
    if project_dir {
        parameters.insert("kernel.project_dir", Value::from(PACKAGE_DIR));
    }
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    // What PHP's autoloader knows of the package's classes.
    let mut classes = (*container.class_registry()).clone();
    register_classes(&mut classes);
    container.set_class_registry(Arc::new(classes));
    let extension = UxInspectorBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap();
    container.register_extension(extension);
    container.load_from_extension("ux_inspector", Some(config))?;
    let passes = container.get_compiler_pass_config();
    passes.set_optimization_passes(Vec::new());
    passes.set_removing_passes(Vec::new());
    container.compile(false)?;
    Ok(container)
}

/// `$container->getDefinition($id)`.
pub fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).unwrap()
}
