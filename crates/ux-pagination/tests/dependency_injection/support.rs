//! Shared setup of the DI tests: `createContainer()`, `getExtension()`
//! and what upstream's tests read from a compiled container.
//!
//! A compiled container is shared (`Arc<Mutex<_>>`) so that it can make
//! the paginator's `tagged_iterator` and the codec's lazy proxy on first
//! use; the tests release it before they use a service.
//!
//! Upstream: symfony/ux-pagination tests/DependencyInjection/UXPaginationExtensionTest.php tests/DependencyInjection/CursorSecretLifecycleTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container takes its class registry as Arc, and is shared as Arc<Mutex<_>>"
)]

use std::env;
use std::sync::{Arc, Mutex};

use php_value::object::EnumCase;
use php_value::{PhpArray, Value};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_ux_pagination::dependency_injection::service_objects::PaginatorObject;
use symfony_ux_pagination::navigation::NavigationMode;
use symfony_ux_pagination::paginator::Paginator;
use symfony_ux_pagination::register_classes;
use symfony_ux_pagination::ux_pagination_bundle::UxPaginationBundle;

/// `NavigationMode::$name`, as the configuration gives it.
pub fn navigation_mode(name: &str) -> Value {
    let mode = [
        NavigationMode::Sliding,
        NavigationMode::Fixed,
        NavigationMode::Full,
    ]
    .into_iter()
    .find(|mode| mode.name() == name)
    .expect("a NavigationMode case");
    Value::Object(
        EnumCase::new(NavigationMode::CLASS, name, Some(Value::from(mode.value()))).object(),
    )
}

/// `sys_get_temp_dir()`.
pub fn temp_dir() -> String {
    env::temp_dir().to_string_lossy().replace('\\', "/")
}

/// A container with the kernel parameters upstream's tests set (all but
/// `kernel.secret`), whose class registry knows the bundle's classes
/// and `classes`.
pub fn bare_container(classes: impl FnOnce(&mut ClassRegistry)) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let temp_dir = temp_dir();
    container
        .set_parameter("kernel.project_dir", Value::from(temp_dir.as_str()))
        .unwrap();
    container
        .set_parameter("kernel.environment", Value::from("test"))
        .unwrap();
    container
        .set_parameter("kernel.build_dir", Value::from(format!("{temp_dir}/build")))
        .unwrap();
    container
        .set_parameter("kernel.debug", Value::Bool(true))
        .unwrap();
    let mut registry = (*container.class_registry()).clone();
    register_classes(&mut registry);
    classes(&mut registry);
    container.set_class_registry(Arc::new(registry));
    container
}

/// `createContainer()`.
pub fn create_container() -> ContainerBuilder {
    let mut container = bare_container(|_| {});
    container
        .set_parameter("kernel.secret", Value::from("kernel-secret"))
        .unwrap();
    container
}

/// `getExtension()`: `(new UXPaginationBundle())->getContainerExtension()`.
pub fn get_extension() -> Arc<dyn ExtensionInterface> {
    UxPaginationBundle::bundle()
        .get_container_extension()
        .unwrap()
        .unwrap()
}

/// `(new UXPaginationBundle())->build($container)`.
pub fn build(container: &mut ContainerBuilder) {
    UxPaginationBundle::bundle().build(container).unwrap();
}

/// `$extension->load($configs, $container)`.
pub fn load(configs: &[PhpArray], container: &mut ContainerBuilder) {
    let configs: Vec<Value> = configs.iter().cloned().map(Value::Array).collect();
    get_extension().load(&configs, container).unwrap();
}

/// `$container->compile()`, then the container shared.
pub fn compile(mut container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));
    container
}

/// `$container->get($id)`.
pub fn get(container: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Value {
    let service = container
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap();
    service.unwrap_or_default()
}

/// `$container->get($id)`, a paginator.
pub fn paginator(container: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Arc<Paginator> {
    let service = get(container, id);
    PaginatorObject::of(&service).expect("a Paginator").unwrap()
}

/// `$container->getAlias($id)->setPublic(true)`.
pub fn make_alias_public(container: &ContainerBuilder, id: &str) {
    container.get_alias(id).unwrap().set_public(true);
}

/// `$container->getDefinition($id)->getArgument($name)`.
pub fn argument(container: &ContainerBuilder, id: &str, name: &str) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .argument(name)
        .unwrap()
}

/// An empty config list.
pub const NO_CONFIG: &[PhpArray] = &[];
