//! tests/Fixtures/TestKernel.php (`FrameworkBundle`, `TwigBundle`,
//! `TwigComponentBundle` and `UXImageBundle`, by environment), on the
//! classes PHP declared when `data/kernel.json` was recorded
//! (`scripts/record.sh image-kernel`), with the Rust constructors of the
//! classes the kernel's services use. [`kernel_test_case()`] is a
//! `KernelTestCase` whose `getKernelClass()` is `TestKernel`.
//!
//! Upstream: symfony/ux-image tests/Fixtures/TestKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Once, PoisonError};
use std::{env, fs, process};

use php_value::{PhpArray, php_array};
use serde_json::Value as Json;
use symfony_cache::dependency_injection as cache_dependency_injection;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleInterface, KernelInterface as _, file_locator,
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
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_property_access::dependency_injection as property_access_dependency_injection;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_twig_bridge::service::register_templates;
use symfony_twig_bundle::TwigBundle;
use symfony_ux_image::ImageUrlGenerator;
use symfony_ux_image::dependency_injection::service_objects::ProviderFactoryObject;
use symfony_ux_image::ux_image_bundle::UxImageBundle;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;

use crate::fixtures::fake_provider_factory::FakeProviderFactory;
use crate::generated;

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-image-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's copy),
/// which the recording writes as `ROOT/project`.
pub const PHP_PROJECT_DIR: &str = "/tmp/ux-image";

/// `TestKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Image\\Tests\\Fixtures\\TestKernel";

/// Makes the package's `templates/` in [`PHP_PROJECT_DIR`] (`TwigBundle`
/// adds the bundle's `@UXImage` path only if the directory exists): the
/// bundle's path is the package's checkout, as in upstream's test.
pub fn project_dir() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let to = Path::new(PHP_PROJECT_DIR).join("templates/components");
    fs::create_dir_all(&to).expect("templates/components");
    for name in ["Image.html.twig", "Picture.html.twig"] {
        fs::copy(
            manifest.join("templates/components").join(name),
            to.join(name),
        )
        .expect("copy");
    }
}

/// The classes PHP declared, the package's files where PHP had them
/// ([`PHP_PROJECT_DIR`]), with the Rust constructors of the classes the
/// kernel's boot creates and of the services the tests use.
pub fn classes() -> ClassRegistry {
    let classes: Json = serde_json::from_str(
        &DATA["classes"]
            .to_string()
            .replace("ROOT/project", PHP_PROJECT_DIR),
    )
    .expect("classes");
    let mut registry = recorded_classes::registry(&classes, &ROOT);
    event_dispatcher_classes(&mut registry);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    symfony_twig_bundle::register_classes(&mut registry);
    symfony_ux_twig_component::register_classes(&mut registry);
    symfony_ux_image::register_classes(&mut registry);
    property_info_classes(&mut registry);
    // The classes the kernel's boot creates.
    kernel_cache_warmer::register_classes(&mut registry);
    cache_clearer::register_classes(&mut registry);
    debug_handlers_listener::register_classes(&mut registry);
    log::register_classes(&mut registry);
    framework_cache_warmer::register_classes(&mut registry);
    test::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    cache_dependency_injection::register_classes(&mut registry);
    logger_object::register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    // The services of the `twig` service and of the components it renders.
    routing::register_classes(&mut registry);
    request_services::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    command::register_classes(&mut registry);
    file_locator::register_classes(&mut registry);
    config_run_time::register_classes(&mut registry);
    container_bag_object::register_classes(&mut registry);
    property_access_dependency_injection::register_classes(&mut registry);
    // `new FakeProviderFactory()`.
    let fake = registry
        .class(FakeProviderFactory::CLASS)
        .map_or_else(
            || ClassMetadata::class(FakeProviderFactory::CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(|_| {
            Ok(ProviderFactoryObject::value(
                FakeProviderFactory::CLASS,
                Arc::new(FakeProviderFactory),
            ))
        });
    registry.add_class(fake);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    registry
}

/// The compiled templates (`build.rs`), for the kernel's Twig loader.
pub fn register_kernel_templates() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_templates("ux-image kernel", || generated::TEMPLATES);
    });
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, the root package, and the packages only the root's
/// require-dev reaches.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    composer::set_root_package("symfony/ux-image");
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
}

/// `final class TestKernel extends Kernel { use MicroKernelTrait; }`.
pub struct ImageTestKernel {
    pub classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for ImageTestKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    /// `sys_get_temp_dir().'/ux_image_bundle/cache/'.self::VERSION_ID.'/'.$this->environment`.
    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache/{}", *ROOT, kernel.get_environment()))
    }

    /// `sys_get_temp_dir().'/ux_image_bundle/log/'.self::VERSION_ID`.
    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", *ROOT)))
    }

    fn register_bundles(
        &self,
        kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles: Vec<Arc<dyn BundleInterface>> =
            vec![Arc::new(FrameworkBundle::new(Platform::default()))];
        if kernel.get_environment() != "no_twig" {
            bundles.push(Arc::new(TwigBundle::new()));
            bundles.push(Arc::new(TwigComponentBundle::new()));
        }
        // The root package of upstream's checkout.
        bundles.push(Arc::new(UxImageBundle::at(PHP_PROJECT_DIR)));
        Ok(bundles)
    }

    fn configure_container(
        &self,
        kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        let environment = kernel.get_environment();
        container.extension(
            "framework",
            php_array![
                "secret" => "S3CRET",
                "test" => true,
                "http_method_override" => false,
                "php_errors" => php_array!["log" => true],
                "handle_all_throwables" => true,
            ],
            false,
        )?;

        if environment != "no_twig" {
            container.extension(
                "twig",
                php_array![
                    "default_path" => format!("{PHP_PROJECT_DIR}/tests/Fixtures/templates"),
                    "strict_variables" => true,
                ],
                false,
            )?;
            container.extension(
                "twig_component",
                php_array![
                    "defaults" => PhpArray::new(),
                    "anonymous_template_directory" => "components",
                ],
                false,
            )?;
        }

        let config = match environment.as_str() {
            "no_auto_format" => php_array!["provider" => "fake://default?auto_format=0"],
            "bare" | "no_twig" => PhpArray::new(),
            "env_placeholder" => php_array!["provider" => "%env(UX_IMAGE_DSN)%"],
            "default_placeholder" => {
                php_array!["provider" => "%env(resolve:default::UX_IMAGE_DSN)%"]
            }
            "preset_typo" => php_array![
                "presets" => php_array![
                    "hero" => php_array![
                        "operations" => php_array!["cloudfare" => php_array!["gravity" => "auto"]],
                    ],
                ],
            ],
            "preset_env_fit" => php_array![
                "provider" => "fake://default",
                "presets" => php_array![
                    "thumbnail" => php_array!["width" => 200, "fit" => "%env(UX_IMAGE_FIT)%"],
                ],
            ],
            _ => php_array![
                "provider" => "fake://default",
                "presets" => php_array![
                    "thumbnail" => php_array![
                        "width" => 200,
                        "height" => 200,
                        "quality" => 70,
                        "operations" => php_array!["fake" => php_array!["sharpen" => 2]],
                    ],
                    "banner" => php_array!["height" => 450],
                ],
            ],
        };
        container.extension("ux_image", config, false)?;

        if ["no_twig", "preset_env_fit"].contains(&environment.as_str()) {
            drop(
                container
                    .services()?
                    .alias("test.ux_image.url_generator", ImageUrlGenerator::CLASS)?
                    .public(),
            );
        }

        if !["bare", "no_twig"].contains(&environment.as_str()) {
            container
                .services()?
                .set(
                    Some("test.ux_image.provider_factory.fake"),
                    Some(FakeProviderFactory::CLASS),
                )?
                .tag(
                    "ux_image.provider_factory",
                    php_array!["provider" => "fake"],
                )?;
        }
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new TestKernel($environment, $debug)`, after [`install()`] and
/// [`project_dir()`].
fn kernel(environment: &str, debug: bool, globals: Arc<Mutex<Globals>>) -> Result<TestKernel> {
    install();
    project_dir();
    register_kernel_templates();
    let kernel: TestKernel = AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(ImageTestKernel {
            classes: Arc::new(classes()),
        })),
        globals,
    )?;
    Ok(kernel)
}

/// The test class's `getKernelClass()`.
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

/// One booted kernel at a time: the kernels share [`PHP_PROJECT_DIR`]
/// and their cache directories, as PHPUnit runs one test at a time.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    #[expect(
        clippy::disallowed_methods,
        reason = "a failed test leaves nothing to undo"
    )]
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    guard
}
