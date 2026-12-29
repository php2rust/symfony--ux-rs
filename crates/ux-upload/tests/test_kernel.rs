//! The kernels of the tests, on the classes that PHP declared when
//! `data/kernel.json` was recorded (`scripts/record.sh upload-kernel`), with
//! the Rust constructors of the classes that the services use:
//!
//! - `TestKernel::Functional`: `tests/Fixtures/Kernel.php`;
//! - `TestKernel::Rendering`: `tests/Rendering/RenderingKernel.php`;
//! - `TestKernel::Extension`: the kernel of `UXUploadBundleExtensionTest`;
//! - `TestKernel::Isolated`: the kernel of `isolated_boot.php`.
//!
//! Every kernel has its own cache directory, so the tests can run at the
//! same time.
//!
//! Upstream: symfony/ux-upload tests/Fixtures/Kernel.php tests/Rendering/RenderingKernel.php

mod classes;
mod files;

use std::result::Result as StdResult;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub use classes::FILESYSTEM;
pub use files::{DATA, ROOT};
use php_value::{PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_config::Error as ConfigError;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dotenv::Globals;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::test::{
    KernelTestCase, KernelTestCaseHooks, TestKernel as BootedKernel,
};
use symfony_http_kernel::kernel::Kernel;
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::configurator::traits::{AddTrait as _, RouteTrait as _};
use symfony_security_bundle::SecurityBundle;
use symfony_stimulus_bundle::stimulus_bundle::StimulusBundle;
use symfony_twig_bundle::TwigBundle;
use symfony_ux_upload::config::ROUTES_PHP;
use symfony_ux_upload::dependency_injection::service_objects::UPLOAD_CONTEXT_RESOLVER_INTERFACE;
use symfony_ux_upload::ux_upload_bundle::UxUploadBundle;

use crate::fixtures::request_header_upload_context_resolver::CLASS as REQUEST_HEADER_RESOLVER;
use crate::kernel_controller;

/// `Symfony\UX\Upload\Tests\Fixtures\Kernel`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Upload\\Tests\\Fixtures\\Kernel";

const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";
const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";
const UPLOADER_INTERFACE: &str = "Symfony\\UX\\Upload\\UploaderInterface";
const UPLOAD_TOKEN_HANDLER: &str = "Symfony\\UX\\Upload\\Token\\UploadTokenHandler";

/// `\Closure(ContainerConfigurator): void`.
type ConfigureServices = Box<dyn Fn(&ContainerConfigurator) -> Result<()> + Send + Sync>;

/// The arguments of the kernel of `UXUploadBundleExtensionTest`.
#[derive(Default)]
pub struct ExtensionOptions {
    pub config: PhpArray,
    pub configure_services: Option<ConfigureServices>,
    pub security_bundle: bool,
}

/// The kernel to boot.
pub enum TestKernel {
    Functional,
    Rendering,
    Extension(ExtensionOptions),
    /// Without the classes of the given namespaces.
    Isolated(&'static [&'static str]),
}

/// The classes of the recorded application.
pub fn recorded_classes() -> Arc<ClassRegistry> {
    Arc::new(classes::classes(&[]))
}

struct AppKernel {
    which: TestKernel,
    classes: Arc<ClassRegistry>,
    /// `getCacheDir()` and `getLogDir()` are in it.
    directory: String,
}

impl AppKernel {
    fn new(which: TestKernel) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let hidden = match which {
            TestKernel::Isolated(hidden) => hidden,
            _ => &[],
        };
        Self {
            which,
            classes: Arc::new(classes::classes(hidden)),
            directory: format!(
                "{}/kernel{}",
                *ROOT,
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ),
        }
    }
}

/// `$container->services()->alias($alias, $id)->public()`.
fn public_alias(container: &ContainerConfigurator, alias: &str, id: &str) -> Result<()> {
    let _alias = container.services()?.alias(alias, id)?.public();
    Ok(())
}

/// `%kernel.project_dir%/var/tests/<name>/{tmp,storage}`.
fn upload_directories(name: &str) -> PhpArray {
    php_array! {
        "storage" => "local",
        "temp_dir" => format!("%kernel.cache_dir%/{name}/tmp"),
        "local_storage" => php_array! {
            "directory" => format!("%kernel.cache_dir%/{name}/storage"),
        },
    }
}

fn merge(mut array: PhpArray, with: &PhpArray) -> PhpArray {
    for (key, value) in with {
        array.insert(key.clone(), value.clone());
    }
    array
}

fn configure_functional(container: &ContainerConfigurator, environment: &str) -> Result<()> {
    container.extension(
        "framework",
        php_array! {
            "secret" => "S3CRET",
            "test" => true,
            "http_method_override" => false,
            "router" => php_array! { "utf8" => true },
            "csrf_protection" => true,
            "lock" => "flock",
            "session" => php_array! {
                "storage_factory_id" => "session.storage.factory.mock_file",
            },
        },
        false,
    )?;
    container.extension(
        "twig",
        php_array! { "default_path" => "%kernel.project_dir%/tests/Fixtures/templates" },
        false,
    )?;
    let config = php_array! {
        "chunk_size" => "64K",
        "allow_anonymous" => environment != "anonymous_disabled",
        "uploaders" => php_array! {
            "avatar" => php_array! {
                "max_size" => "1K",
                "allowed_types" => php_array!["image/png"],
            },
        },
    };
    container.extension(
        "ux_upload",
        merge(upload_directories("uploads"), &config),
        false,
    )?;
    let services = container.services()?;
    let _resolver = services
        .set(Some(REQUEST_HEADER_RESOLVER), None)?
        .autowire(true)?;
    public_alias(
        container,
        UPLOAD_CONTEXT_RESOLVER_INTERFACE,
        REQUEST_HEADER_RESOLVER,
    )
}

fn configure_rendering(container: &ContainerConfigurator) -> Result<()> {
    container.extension(
        "framework",
        php_array! {
            "secret" => "ux-upload-rendering",
            "http_method_override" => false,
            "test" => true,
            "router" => php_array! { "utf8" => true },
        },
        false,
    )?;
    container.extension(
        "twig",
        php_array! {
            "default_path" => "%kernel.project_dir%/tests/Rendering/templates",
            "form_themes" => php_array!["upload_global_theme.html.twig"],
        },
        false,
    )?;
    container.extension("ux_upload", upload_directories("rendering"), false)?;
    public_alias(container, "test.form.factory", "form.factory")?;
    public_alias(container, "test.twig", "twig")
}

fn configure_extension(
    container: &ContainerConfigurator,
    options: &ExtensionOptions,
) -> Result<()> {
    let mut framework = php_array! {
        "secret" => "S0CRET",
        "http_method_override" => false,
        "test" => true,
        "lock" => "flock",
        "csrf_protection" => true,
        "session" => php_array! {
            "storage_factory_id" => "session.storage.factory.mock_file",
        },
    };
    if options.config.get(&"rate_limiter".into()).is_some() {
        let limiter = php_array! {
            "policy" => "sliding_window",
            "limit" => 1,
            "interval" => "1 minute",
        };
        framework.insert(
            "rate_limiter",
            php_array! { "ux_upload_init" => limiter }.into(),
        );
    }
    container.extension("framework", framework, false)?;
    if options.security_bundle {
        container.extension(
            "security",
            php_array! {
                "providers" => php_array! {
                    "users" => php_array! { "memory" => PhpArray::new() },
                },
                "firewalls" => php_array! {
                    "main" => php_array! { "security" => false },
                },
            },
            false,
        )?;
    }
    container.extension(
        "ux_upload",
        merge(upload_directories("uploads"), &options.config),
        false,
    )?;
    if let Some(configure_services) = &options.configure_services {
        configure_services(container)?;
    }
    for (alias, id) in [
        ("test.form_factory", FORM_FACTORY_INTERFACE),
        ("test.request_stack", REQUEST_STACK),
        ("test.uploaders", "ux_upload.uploaders"),
        ("test.upload_token_handler", UPLOAD_TOKEN_HANDLER),
        ("test.cleanup_command", "ux_upload.command.cleanup"),
    ] {
        public_alias(container, alias, id)?;
    }
    Ok(())
}

fn configure_isolated(container: &ContainerConfigurator) -> Result<()> {
    container.extension(
        "framework",
        php_array! {
            "secret" => "S0CRET",
            "http_method_override" => false,
            "test" => true,
            "csrf_protection" => false,
            "session" => php_array! {
                "storage_factory_id" => "session.storage.factory.mock_file",
            },
            "lock" => "flock",
        },
        false,
    )?;
    container.extension("ux_upload", upload_directories("uploads"), false)?;
    for (alias, id) in [
        ("test.form_factory", FORM_FACTORY_INTERFACE),
        ("test.request_stack", REQUEST_STACK),
        ("test.uploader", UPLOADER_INTERFACE),
    ] {
        public_alias(container, alias, id)?;
    }
    Ok(())
}

impl MicroKernelSubclass for AppKernel {
    fn class(&self) -> &'static str {
        match self.which {
            TestKernel::Functional => KERNEL_CLASS,
            TestKernel::Rendering => "Symfony\\UX\\Upload\\Tests\\Rendering\\RenderingKernel",
            _ => classes::ANONYMOUS_KERNEL,
        }
    }

    fn methods(&self) -> Vec<String> {
        vec![]
    }

    /// The PHP extensions of the recording (`FrameworkExtension` enables
    /// sessions only with the session extension).
    fn platform(&self) -> Platform {
        let extensions = DATA["extensions"].as_array().expect("extensions");
        Platform {
            extensions: extensions
                .iter()
                .filter_map(|extension| extension.as_str().map(str::to_owned))
                .collect(),
        }
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(files::project_dir())
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", self.directory))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", self.directory)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles: Vec<Arc<dyn BundleInterface>> =
            vec![Arc::new(FrameworkBundle::new(self.platform()))];
        if !matches!(self.which, TestKernel::Isolated(_)) {
            bundles.push(Arc::new(TwigBundle::new()));
        }
        match &self.which {
            TestKernel::Functional | TestKernel::Rendering => {
                bundles.push(Arc::new(StimulusBundle::new()));
            }
            TestKernel::Extension(options) if options.security_bundle => {
                bundles.push(Arc::new(SecurityBundle::new()));
            }
            _ => {}
        }
        bundles.push(Arc::new(UxUploadBundle::bundle()));
        Ok(bundles)
    }

    fn configure_container(
        &self,
        kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        match &self.which {
            TestKernel::Functional => configure_functional(container, &kernel.get_environment()),
            TestKernel::Rendering => configure_rendering(container),
            TestKernel::Extension(options) => configure_extension(container, options),
            TestKernel::Isolated(_) => configure_isolated(container),
        }
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> StdResult<(), ConfigError> {
        let import = |resource: &str| routes.import(resource, None, false, &Value::Null);
        match self.which {
            TestKernel::Functional => {
                import("@UXUploadBundle/config/routes.php")?.prefix("/_ux/upload", false)?;
                routes
                    .add("profile", "/profile")?
                    .controller("kernel::profile")?;
            }
            TestKernel::Rendering => {
                import(&format!("vendor://{ROUTES_PHP}"))?.prefix("/_upload", false)?;
            }
            _ => {
                import(&format!("vendor://{ROUTES_PHP}"))?;
            }
        }
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(Arc::clone(&self.classes))
    }
}

/// `new Kernel($environment, $debug)`.
fn create_kernel(
    which: TestKernel,
    environment: &str,
    debug: bool,
    globals: Arc<Mutex<Globals>>,
) -> Result<BootedKernel> {
    files::install();
    kernel_controller::declare();
    let kernel = AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(AppKernel::new(which))),
        globals,
    )?;
    Ok(kernel)
}

/// A booted kernel; the end of the test shuts it down.
pub struct Booted(BootedKernel);

impl Booted {
    /// `$kernel->getContainer()->get($id)`.
    pub fn get(&self, id: &str) -> Value {
        self.0
            .get_container()
            .and_then(|container| container.get(id, InvalidBehavior::Exception))
            .unwrap_or_else(|error| panic!("{id}: {error}"))
            .unwrap_or_default()
    }

    /// `$kernel->getContainer()->has($id)`.
    pub fn has(&self, id: &str) -> bool {
        self.0.get_container().expect("a container").has(id)
    }
}

impl Drop for Booted {
    fn drop(&mut self) {
        let _ = self.0.shutdown();
    }
}

/// `new Kernel('test', false)`, booted.
///
/// # Errors
///
/// What `boot()` throws.
pub fn boot(which: TestKernel) -> Result<Booted> {
    let debug = matches!(which, TestKernel::Rendering);
    let globals = Arc::new(Mutex::new(Globals::new()));
    let kernel = Booted(create_kernel(which, "test", debug, globals)?);
    kernel.0.boot()?;
    Ok(kernel)
}

/// The hooks of a `WebTestCase` on [`TestKernel::Functional`].
pub struct Hooks(Arc<Mutex<Globals>>);

impl KernelTestCaseHooks for Hooks {
    fn class(&self) -> &'static str {
        "Symfony\\UX\\Upload\\Tests\\Functional\\UploadOverHttpTest"
    }

    fn get_kernel_class(&self, _test: &KernelTestCase<Self>) -> Result<String> {
        Ok(KERNEL_CLASS.to_owned())
    }

    fn new_kernel(
        &self,
        _class: &str,
        environment: &str,
        debug: bool,
    ) -> Option<Result<BootedKernel>> {
        let globals = Arc::clone(&self.0);
        Some(create_kernel(
            TestKernel::Functional,
            environment,
            debug,
            globals,
        ))
    }
}

/// The `KernelTestCase` of the functional tests.
pub fn kernel_test_case() -> KernelTestCase<Hooks> {
    let globals = Arc::new(Mutex::new(Globals::new()));
    KernelTestCase::with_globals(Hooks(Arc::clone(&globals)), globals)
}

/// The strings of a recorded list.
fn strings(json: &Json) -> impl Iterator<Item = &str> {
    json.as_array()
        .expect("a list")
        .iter()
        .filter_map(Json::as_str)
}
