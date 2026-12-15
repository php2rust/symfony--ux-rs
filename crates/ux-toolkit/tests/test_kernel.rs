//! tests/Fixtures/Kernel.php (`FrameworkBundle`, `TwigBundle`,
//! `TwigComponentBundle`, `TwigExtraBundle`, `UXIconsBundle`, the Tailwind
//! bundle and `UXToolkitBundle`), on the classes PHP declared when
//! `data/kernel.json` was recorded (`scripts/record.sh toolkit-kernel`),
//! with the Rust constructors of the classes the kernel's services use.
//! [`kernel_test_case()`] is a `KernelTestCase` whose `getKernelClass()`
//! is `Kernel`.
//!
//! The kernel's project directory is this crate (PHP's is the package's
//! checkout): its `kits/`, `templates/` and `tests/data/Fixtures/icons`
//! are the package's `kits/`, `templates/` and `tests/Fixtures/icons`.
//!
//! Upstream: symfony/ux-toolkit tests/Fixtures/Kernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), and Twig its extensions (Rc), as PHP shares objects"
)]

use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once, PoisonError};
use std::{env, fs, process};

use php_value::{PhpArray, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection as cache_dependency_injection;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelInterface as _, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    env_var_classes, logger_object, recorded_classes, service_locator, services_resetter,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::test::{KernelTestCase, KernelTestCaseHooks, TestKernel};
use symfony_framework_bundle::{
    FrameworkBundle, cache_warmer as framework_cache_warmer, command, http_services,
    request_services, routing, secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_mime::dependency_injection::register_classes as mime_classes;
use symfony_property_access::dependency_injection as property_access_dependency_injection;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_twig_bridge::service::{ExtensionObject, register_templates};
use symfony_twig_bundle::TwigBundle;
use symfony_ux_icons::dependency_injection as ux_icons_dependency_injection;
use symfony_ux_icons::ux_icons_bundle::UXIconsBundle;
use symfony_ux_toolkit::kit::kit_context_runner::register_kit_templates;
use symfony_ux_toolkit::ux_toolkit_bundle::UxToolkitBundle;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;
use twig::extension::Extension;
use twig_extra_bundle::TwigExtraBundle;
use twig_html_extra::HtmlExtension;
use twig_intl_extra::IntlExtension;
use twig_tailwind_extra::bundle::TalesFromADevTwigExtraTailwindBundle;
use twig_tailwind_extra::bundle::service_objects::register_classes as tailwind_classes;

use crate::fixtures::security_twig_stub_extension::{
    CLASS as SECURITY_TWIG_STUB_EXTENSION, SecurityTwigStubExtension,
};
use crate::generated;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-toolkit-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory: this crate.
pub static PROJECT_DIR: LazyLock<String> =
    LazyLock::new(|| env!("CARGO_MANIFEST_DIR").replace('\\', "/"));

/// `Kernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Fixtures\\Kernel";

/// `Twig\Extra\Html\HtmlExtension`.
const HTML_EXTENSION: &str = "Twig\\Extra\\Html\\HtmlExtension";

/// `Twig\Extra\Intl\IntlExtension`.
const INTL_EXTENSION: &str = "Twig\\Extra\\Intl\\IntlExtension";

/// `Symfony\Bridge\Twig\Extension\StopwatchExtension`.
const STOPWATCH_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\StopwatchExtension";

/// `TwigBundle`'s `twig.extension.debug.stopwatch` (symfony/stopwatch is
/// installed), which symfony-twig-bridge cannot construct: a stand-in
/// without its `{% stopwatch %}` tag, which no kit template uses.
#[derive(Debug)]
struct StopwatchExtensionStandIn;

impl Extension for StopwatchExtensionStandIn {
    fn name(&self) -> &'static str {
        STOPWATCH_EXTENSION
    }
}

/// Takes back the `twig` service's calls that `TwigExtraBundle`'s
/// `MissingExtensionSuggestorPass` adds in debug: symfony-twig-bridge's
/// environment has no `registerUndefined*Callback()` methods. Only the
/// message of an error on an unknown filter, function or tag differs
/// (no "Try running composer require ..." hint); the kits' templates
/// have none.
#[derive(Debug)]
struct NoMissingExtensionSuggestions;

impl CompilerPassInterface for NoMissingExtensionSuggestions {
    fn class(&self) -> &'static str {
        "Symfony\\UX\\Toolkit\\Tests\\NoMissingExtensionSuggestions"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.has_definition("twig") {
            let twig = container.get_definition("twig")?;
            for method in [
                "registerUndefinedFilterCallback",
                "registerUndefinedFunctionCallback",
                "registerUndefinedTokenParserCallback",
            ] {
                twig.remove_method_call(method);
            }
        }
        Ok(())
    }
}

/// `class` with the constructor of a twig-bridge extension service that
/// makes `extension` for each thread's environment.
fn extension_class(
    registry: &mut ClassRegistry,
    class: &'static str,
    extension: fn() -> Rc<dyn Extension>,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(move |_| Ok(ExtensionObject::value(class, move || Ok(extension()))));
    registry.add_class(metadata);
}

/// The classes PHP declared, the package's files where PHP had them
/// ([`PROJECT_DIR`]), with the Rust constructors of the classes the
/// kernel's boot creates and of the services the tests use.
pub fn classes() -> ClassRegistry {
    let classes: Json = serde_json::from_str(
        &DATA["classes"]
            .to_string()
            .replace("ROOT/project", &PROJECT_DIR),
    )
    .expect("classes");
    let mut registry = recorded_classes::registry(&classes, &ROOT);
    register_run_time_classes(&mut registry);
    extension_class(&mut registry, SECURITY_TWIG_STUB_EXTENSION, || {
        Rc::new(SecurityTwigStubExtension)
    });
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    registry
}

/// The Rust constructors of the classes the kernels' boot creates and of
/// the services the tests use.
pub fn register_run_time_classes(registry: &mut ClassRegistry) {
    event_dispatcher_classes(registry);
    symfony_console_dependency_injection::register_classes(registry);
    env_var_classes::register_classes(registry);
    service_locator::register_classes(registry);
    http_client_classes(registry);
    symfony_twig_bundle::register_classes(registry);
    symfony_ux_twig_component::register_classes(registry);
    ux_icons_dependency_injection::register_classes(registry);
    tailwind_classes(registry);
    symfony_ux_toolkit::register_classes(registry);
    mime_classes(registry);
    property_info_classes(registry);
    // The classes the kernel's boot creates.
    kernel_cache_warmer::register_classes(registry);
    cache_clearer::register_classes(registry);
    debug_handlers_listener::register_classes(registry);
    log::register_classes(registry);
    framework_cache_warmer::register_classes(registry);
    test::register_classes(registry);
    secrets::register_classes(registry);
    cache_dependency_injection::register_classes(registry);
    logger_object::register_classes(registry);
    services_resetter::register_classes(registry);
    // The services of the `twig` service and of the components it renders.
    routing::register_classes(registry);
    request_services::register_classes(registry);
    http_services::register_classes(registry);
    command::register_classes(registry);
    file_locator::register_classes(registry);
    config_run_time::register_classes(registry);
    container_bag_object::register_classes(registry);
    property_access_dependency_injection::register_classes(registry);
    // TwigExtraBundle's extensions and the kernel's fixture.
    extension_class(registry, HTML_EXTENSION, || {
        Rc::new(HtmlExtension::new(None))
    });
    extension_class(registry, INTL_EXTENSION, || {
        Rc::new(IntlExtension::new())
    });
    extension_class(registry, STOPWATCH_EXTENSION, || {
        Rc::new(StopwatchExtensionStandIn)
    });
}

/// The compiled templates (`build.rs`): the bundle's, the kits' and the
/// tests' strings.
pub fn register_kernel_templates() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_templates("ux-toolkit kernel", || generated::kernel::TEMPLATES);
        register_templates("ux-toolkit kits", generated::kits::recipes);
        register_templates("ux-toolkit strings", || generated::kits::strings::TEMPLATES);
        register_kit_templates("ux-toolkit kits", generated::kits::recipes);
    });
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, the root package, and the packages only the root's
/// require-dev reaches.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    composer::set_root_package("symfony/ux-toolkit");
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
}

/// `final class Kernel extends BaseKernel { use MicroKernelTrait; }`.
pub struct ToolkitTestKernel {
    pub classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for ToolkitTestKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(PROJECT_DIR.clone())
    }

    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache/{}", *ROOT, kernel.get_environment()))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", *ROOT)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(Platform::default())),
            Arc::new(TwigBundle::new()),
            Arc::new(TwigComponentBundle::new()),
            Arc::new(TwigExtraBundle::new()),
            Arc::new(UXIconsBundle::new()),
            Arc::new(TalesFromADevTwigExtraTailwindBundle::new()),
            Arc::new(UxToolkitBundle::bundle()),
        ])
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container.extension(
            "framework",
            php_array![
                "secret" => "S3CRET",
                "test" => true,
                "router" => php_array!["utf8" => true],
                "secrets" => false,
                "http_method_override" => false,
                "php_errors" => php_array!["log" => true],
                "property_access" => true,
                "http_client" => true,
                "handle_all_throwables" => true,
                "property_info" => php_array!["with_constructor_extractor" => false],
            ],
            false,
        )?;

        container.extension(
            "twig",
            php_array!["default_path" => format!("{}/kits", *PROJECT_DIR)],
            false,
        )?;

        container.extension(
            "twig_component",
            php_array![
                "anonymous_template_directory" => "components/",
                "defaults" => PhpArray::new(),
            ],
            false,
        )?;

        // Kit icons are vendored under tests/Fixtures/icons to render offline.
        container.extension(
            "ux_icons",
            php_array![
                "icon_dir" => format!("{}/tests/data/Fixtures/icons", *PROJECT_DIR),
                "iconify" => php_array!["on_demand" => false],
            ],
            false,
        )?;

        let services = container.services()?;
        services
            .set(None, Some(SECURITY_TWIG_STUB_EXTENSION))?
            .tag("twig.extension", PhpArray::new())?;
        for (alias, id) in [
            ("ux_toolkit.kit.kit_factory", ".ux_toolkit.kit.kit_factory"),
            (
                "ux_toolkit.kit.kit_synchronizer",
                ".ux_toolkit.kit.kit_synchronizer",
            ),
            (
                "ux_toolkit.registry.registry_factory",
                ".ux_toolkit.registry.registry_factory",
            ),
            ("ux_toolkit.registry.local", ".ux_toolkit.registry.local"),
        ] {
            drop(services.alias(alias, id)?.public());
        }
        Ok(())
    }

    /// The test glue's pass, after `TwigExtraBundle`'s (priority 0).
    fn build(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(NoMissingExtensionSuggestions),
            PassType::BeforeOptimization,
            -100,
        )?;
        Ok(())
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new Kernel($environment, $debug)`, after [`install()`].
fn kernel(environment: &str, debug: bool, globals: Arc<Mutex<Globals>>) -> Result<TestKernel> {
    install();
    register_kernel_templates();
    let kernel: TestKernel = AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(ToolkitTestKernel {
            classes: Arc::new(classes()),
        })),
        globals,
    )?;
    Ok(kernel)
}

/// The test class's `getKernelClass()` (phpunit.dist.xml's
/// `KERNEL_CLASS`).
pub struct Hooks(pub &'static str, Arc<Mutex<Globals>>);

impl KernelTestCaseHooks for Hooks {
    fn class(&self) -> &str {
        self.0
    }

    fn get_kernel_class(&self, _test: &KernelTestCase<Self>) -> Result<String> {
        Ok(KERNEL_CLASS.to_owned())
    }

    fn new_kernel(
        &self,
        class: &str,
        environment: &str,
        debug: bool,
    ) -> Option<Result<TestKernel>> {
        (class == KERNEL_CLASS).then(|| kernel(environment, debug, Arc::clone(&self.1)))
    }
}

/// The `KernelTestCase` of the test class `class`.
pub fn kernel_test_case(class: &'static str) -> KernelTestCase<Hooks> {
    let globals = Arc::new(Mutex::new(Globals::new()));
    KernelTestCase::with_globals(Hooks(class, Arc::clone(&globals)), globals)
}

/// One booted kernel at a time: the kernels share their cache
/// directories, as PHPUnit runs one test at a time.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    #[expect(
        clippy::disallowed_methods,
        reason = "a failed test leaves nothing to undo"
    )]
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    guard
}
