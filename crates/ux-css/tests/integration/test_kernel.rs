//! `TestKernel` and `TestLogger` of tests/Fixtures: `FrameworkBundle`,
//! `TwigBundle`, `UXCssBundle` and, when asked, `TwigComponentBundle`, on
//! the classes PHP declared when `data/kernel.json` was recorded
//! (`scripts/record.sh css-kernel`), with the Rust constructors of the
//! classes the kernel's services use.
//!
//! Upstream: symfony/ux-css tests/Fixtures/TestKernel.php tests/Fixtures/TestLogger.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::rc::Rc;
use std::result::Result as StdResult;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Once};
use std::time::{Duration, SystemTime};
use std::{env, fs, mem, process};

use php_value::{Handle, PhpArray, Thrown, Value, php_array};
use psr_log::{Context, LoggerInterface};
use serde_json::Value as Json;
use symfony_cache::dependency_injection::register_classes as cache_classes;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::config::run_time as config_run_time;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleInterface, KernelInterface as _, file_locator,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::logger_object::LoggerObject;
use symfony_dependency_injection::parameter_bag::container_bag_object;
use symfony_dependency_injection::{
    ContainerBuilder, env_var_classes, logger_object, recorded_classes, service_locator,
    services_resetter,
};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::console::Application;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::test::TestContainer;
use symfony_framework_bundle::{
    FrameworkBundle, clock_services, command, http_services, request_services, secrets, test,
};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::{Kernel, KernelInterface};
use symfony_http_kernel::{
    cache_clearer, cache_warmer as kernel_cache_warmer, debug_handlers_listener, log,
};
use symfony_mime::dependency_injection::register_classes as mime_classes;
use symfony_property_access::dependency_injection::register_classes as property_access_classes;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject, register_templates};
use symfony_twig_bundle::{TwigBundle, register_classes as twig_bundle_classes};
use symfony_ux_css::dependency_injection::service_objects::{
    register_classes as css_classes, service_of,
};
use symfony_ux_css::ux_css_bundle::UxCssBundle;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;
use twig::extension::Extension;
use twig::source::Source;
use twig_html_extra::HtmlExtension;

use super::{asset_mapper_services, generated};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-css-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

const KERNEL_CLASS: &str = "Symfony\\UX\\Css\\Tests\\Fixtures\\TestKernel";
const TEST_LOGGER: &str = "Symfony\\UX\\Css\\Tests\\Fixtures\\TestLogger";
const HTML_EXTENSION: &str = "Twig\\Extra\\Html\\HtmlExtension";

/// The recorded value at `key`.
pub fn recorded(key: &str) -> &'static Json {
    &DATA[key]
}

/// `TestKernel::temporaryDirectory()`.
pub fn temporary_directory() -> String {
    static UNIQUE: AtomicUsize = AtomicUsize::new(0);
    format!("{}/{}", *ROOT, UNIQUE.fetch_add(1, Ordering::SeqCst))
}

/// `TestLogger`.
#[derive(Debug, Default)]
pub struct TestLogger(Mutex<Vec<String>>);

impl TestLogger {
    /// The messages of `cleanLogs()`.
    pub fn clean_logs(&self) -> Vec<String> {
        mem::take(&mut self.0.lock().unwrap())
    }
}

impl LoggerInterface for TestLogger {
    fn log(&self, _level: psr_log::LogLevel, message: &str, _context: Context) {
        self.0.lock().unwrap().push(message.to_owned());
    }
}

/// The class `class` with a constructor.
fn with_constructor(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes, of the classes the kernel's boot creates and of the services
/// that the tests use.
fn classes(test_logger: Arc<TestLogger>) -> ClassRegistry {
    static RECORDED: LazyLock<ClassRegistry> = LazyLock::new(|| {
        let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
        env_var_classes::register_classes(&mut registry);
        service_locator::register_classes(&mut registry);
        event_dispatcher_classes(&mut registry);
        symfony_console_dependency_injection::register_classes(&mut registry);
        http_client_classes(&mut registry);
        cache_classes(&mut registry);
        mime_classes(&mut registry);
        property_info_classes(&mut registry);
        property_access_classes(&mut registry);
        twig_bundle_classes(&mut registry);
        symfony_ux_twig_component::register_classes(&mut registry);
        css_classes(&mut registry);
        kernel_cache_warmer::register_classes(&mut registry);
        cache_clearer::register_classes(&mut registry);
        debug_handlers_listener::register_classes(&mut registry);
        log::register_classes(&mut registry);
        logger_object::register_classes(&mut registry);
        services_resetter::register_classes(&mut registry);
        test::register_classes(&mut registry);
        secrets::register_classes(&mut registry);
        http_services::register_classes(&mut registry);
        request_services::register_classes(&mut registry);
        command::register_classes(&mut registry);
        clock_services::register_classes(&mut registry);
        file_locator::register_classes(&mut registry);
        config_run_time::register_classes(&mut registry);
        container_bag_object::register_classes(&mut registry);
        asset_mapper_services::register_classes(&mut registry);
        with_constructor(&mut registry, HTML_EXTENSION, |_| {
            Ok(ExtensionObject::value(HTML_EXTENSION, || {
                let extension: Rc<dyn Extension> = Rc::new(HtmlExtension::new(None));
                Ok(extension)
            }))
        });
        registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
        registry
    });
    let mut registry = RECORDED.clone();
    with_constructor(&mut registry, TEST_LOGGER, move |_| {
        let logger: Arc<dyn LoggerInterface> = Arc::<TestLogger>::clone(&test_logger);
        Ok(Value::new_object(LoggerObject::new(TEST_LOGGER, logger)))
    });
    registry
}

/// `vendor/composer/installed.php` of the recorded install, and the
/// compiled templates of the tests.
fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let versions = recorded_classes::installed_versions(&DATA["versions"]);
        composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
        let dev = DATA["dev"].as_array().expect("dev");
        composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
        register_templates("ux-css css", || generated::css::TEMPLATES);
        register_templates("ux-css cva", || generated::cva::TEMPLATES);
        register_templates("ux-css component", || generated::component::TEMPLATES);
    });
}

/// `TestKernel::process()`.
#[derive(Debug)]
struct PublicServices;

impl CompilerPassInterface for PublicServices {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        for id in [
            "ux_css.class_name_generator",
            "ux_css.engine",
            "ux_css.css_generator",
            "ux_css.twig.node_visitor",
            "ux_css.stylesheet_dumper",
            "twig",
        ] {
            container.get_definition(id)?.set_public(true);
        }
        Ok(())
    }
}

/// The constructor arguments of `TestKernel`, without `$environment`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the constructor arguments of the PHP class"
)]
pub struct Options {
    /// `$uxCssConfig`.
    pub config: PhpArray,
    /// `$debug`.
    pub debug: bool,
    /// `$projectDir`.
    pub project_dir: Option<String>,
    /// `$withTwigComponent`.
    pub with_twig_component: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            config: PhpArray::new(),
            debug: true,
            project_dir: None,
            with_twig_component: false,
        }
    }
}

/// `final class TestKernel extends Kernel implements CompilerPassInterface`.
struct TestKernel {
    classes: Arc<ClassRegistry>,
    options: Options,
    build_dir: String,
}

impl MicroKernelSubclass for TestKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        let project_dir = self.options.project_dir.clone();
        Ok(project_dir.unwrap_or_else(|| format!("{}/project", self.build_dir)))
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.build_dir.clone())
    }

    fn get_build_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.build_dir.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", self.build_dir)))
    }

    fn build(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        container.add_compiler_pass(Pass::new(PublicServices), PassType::BeforeOptimization, 0)?;
        Ok(())
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles: Vec<Arc<dyn BundleInterface>> = vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(TwigBundle::new()),
            Arc::new(UxCssBundle::bundle()),
        ];
        if self.options.with_twig_component {
            bundles.push(Arc::new(TwigComponentBundle::new()));
        }
        Ok(bundles)
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        let mut framework = php_array!["secret" => "secret", "test" => true];
        if self.options.project_dir.is_some() {
            framework.insert(
                "asset_mapper",
                Value::Array(php_array!["paths" => PhpArray::new()]),
            );
        }
        let templates = self.options.project_dir.as_ref().map_or_else(
            || format!("{}/tests/fixtures/templates", env!("CARGO_MANIFEST_DIR")),
            |project_dir| format!("{project_dir}/templates"),
        );
        container.extension("framework", framework, false)?;
        container.extension(
            "twig",
            php_array!["default_path" => templates, "strict_variables" => true],
            false,
        )?;
        container.extension("ux_css", self.options.config.clone(), false)?;
        if self.options.with_twig_component {
            container.extension(
                "twig_component",
                php_array![
                    "defaults" => PhpArray::new(),
                    "anonymous_template_directory" => "components/",
                ],
                false,
            )?;
        }
        container
            .services()?
            .set(Some("logger"), Some(TEST_LOGGER))?
            .public()?;
        container
            .services()?
            .set(Some(HTML_EXTENSION), None)?
            .tag("twig.extension", PhpArray::new())?;
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// A booted `TestKernel`, shut down and without its files when it is
/// dropped.
pub struct App {
    kernel: Arc<MicroAppKernel<TestKernel>>,
    build_dir: String,
    /// The `logger` service.
    pub logger: Arc<TestLogger>,
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.kernel.shutdown();
        let _ = fs::remove_dir_all(&self.build_dir);
    }
}

impl App {
    /// `$kernel = new TestKernel(...); $kernel->boot();`, in the build
    /// directory `build_dir`.
    pub fn boot_in(build_dir: String, options: Options) -> Result<Self> {
        install();
        let logger = Arc::new(TestLogger::default());
        let kernel = AbstractKernel::with_globals(
            "test",
            options.debug,
            Kernel::wrap(MicroKernel::new(TestKernel {
                classes: Arc::new(classes(Arc::clone(&logger))),
                options,
                build_dir: build_dir.clone(),
            })),
            Arc::new(Mutex::new(globals())),
        )?;
        let app = Self {
            kernel,
            build_dir,
            logger,
        };
        app.kernel.boot()?;
        Ok(app)
    }

    /// `$kernel = new TestKernel(...); $kernel->boot();`.
    pub fn boot(options: Options) -> Result<Self> {
        Self::boot_in(temporary_directory(), options)
    }

    /// `self::getContainer()->get($id)`.
    pub fn get(&self, id: &str) -> Value {
        let container = self.kernel.get_container().unwrap();
        let container = container
            .get("test.service_container", InvalidBehavior::Exception)
            .unwrap()
            .unwrap();
        let container = TestContainer::from_value(&container).unwrap();
        let service = container.get(id, InvalidBehavior::Exception).unwrap();
        service.unwrap()
    }

    /// The Rust value of a service of the package.
    pub fn service<T: Send + Sync + 'static>(&self, id: &str) -> Arc<T> {
        service_of(&self.get(id)).unwrap_or_else(|| panic!("{id} is another service"))
    }

    /// The `twig` service.
    pub fn twig(&self) -> Arc<EnvironmentObject> {
        EnvironmentObject::of(&self.get("twig")).unwrap()
    }

    /// `$twig->createTemplate($template)->render($context)`.
    pub fn render(&self, template: &str, context: PhpArray) -> StdResult<String, Thrown> {
        let twig = self.get("twig");
        let twig = twig.as_object().unwrap();
        let wrapper = twig
            .call_method("createTemplate", &[Value::from(template)])
            .unwrap()?;
        let html = wrapper
            .as_object()
            .unwrap()
            .call_method("render", &[Value::Array(context)])
            .unwrap()?;
        Ok(crate::text(&html).to_owned())
    }

    /// `$twig->compileSource(new Source($template, 'test.html.twig'))`.
    pub fn compile(&self, template: &str) -> StdResult<String, twig::Error> {
        let source = Source::new(template.as_bytes().to_vec(), "test.html.twig");
        self.twig()
            .with_environment(|twig| twig.compile_source(source))
    }

    /// `$kernel->handle(Request::create($uri))`.
    pub fn handle(&self, uri: &str) -> Handle<Response> {
        let request = Handle::new(Request::create(uri).unwrap());
        self.kernel
            .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
            .unwrap()
    }
}

impl App {
    /// `new CommandTester((new Application($kernel))->find($name))` run with
    /// `$input`: the status code and the display.
    pub fn run_command(&self, name: &str, input: PhpArray) -> (i64, String) {
        let kernel: Arc<dyn KernelInterface> = self.kernel.clone();
        let command = Application::new(kernel).unwrap().find(name).unwrap();
        let mut tester = CommandTester::new(command);
        let status = tester.execute(input, ExecuteOptions::default()).unwrap();
        (status, tester.get_display(false).unwrap())
    }
}

/// The kernel's globals: `$_SERVER['APP_RUNTIME_MODE']` is `web=1`, so the
/// error pages are made by `HtmlErrorRenderer` (symfony-rs has no
/// constructor for the renderer that PHPUnit's CLI gets). The tests read
/// only the status codes of those pages.
fn globals() -> Globals {
    let mut globals = Globals::new();
    globals
        .server
        .insert("APP_RUNTIME_MODE", Value::from("web=1"));
    globals
}

/// `sys_get_temp_dir().'/ux_css_project_'.uniqid()`: a project whose files
/// are removed at the end.
pub struct Project {
    pub dir: String,
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Project {
    /// A new project with the directories `dirs`.
    pub fn new(dirs: &[&str]) -> Self {
        let dir = temporary_directory();
        for name in dirs {
            fs::create_dir_all(format!("{dir}/{name}")).unwrap();
        }
        Self { dir }
    }

    /// `writeTemplate()`: `$modifiedAt` is a minute ago when `is_new` is
    /// false.
    pub fn write_template(&self, name: &str, code: &str, is_new: bool) {
        let path = format!("{}/templates/{name}", self.dir);
        fs::write(&path, code).unwrap();
        if !is_new {
            let time = SystemTime::now() - Duration::from_mins(1);
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(time).unwrap();
        }
    }

    /// `stylesheetPath()`.
    pub fn stylesheet_path(&self) -> String {
        format!("{}/var/ux_css/styles.css", self.dir)
    }

    /// `readStylesheet()`.
    pub fn read_stylesheet(&self) -> String {
        fs::read_to_string(self.stylesheet_path()).unwrap()
    }
}
