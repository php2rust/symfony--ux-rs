//! tests/Fixtures/Navigation: `NavigationKernel` (`FrameworkBundle` and
//! `UXNativeBundle`, with sessions and the bundle's routes) and its
//! `NoteController`, on the classes and with the constructors of
//! [`crate::test_kernel`].
//!
//! Upstream: symfony/ux-native tests/Fixtures/Navigation/NavigationKernel.php tests/Fixtures/Navigation/NoteController.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles, the class registry and throwables (Arc), as PHP shares objects"
)]

use std::result::Result as StdResult;
use std::sync::{Arc, Mutex};
use std::{env, fs};

use php_value::constants::Registry;
use php_value::{Handle, PhpArray, PhpObject, Thrown, Value, php_array};
use serde_json::Value as Json;
use symfony_config::Error as ConfigError;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFileLoader, SharedContainer};
use symfony_dotenv::Globals;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::micro_kernel_trait::{
    MicroAppKernel, MicroKernel, MicroKernelSubclass,
};
use symfony_framework_bundle::test::{KernelTestCase, KernelTestCaseHooks, TestKernel};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::flash::flash_bag_interface::FlashBagInterface;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry as ControllerClasses, Method};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::program::{self, Program};
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _, RoutingConfigurator};
use symfony_ux_native::config::php_files_in;
use symfony_ux_native::controller::historical_location_controller;
use symfony_ux_native::navigation::HistoricalLocation;
use symfony_ux_native::navigation::native_navigator::CLASS as NATIVE_NAVIGATOR;
use symfony_ux_native::service_objects::NativeNavigatorObject;
use symfony_ux_native::ux_native_bundle::UxNativeBundle;

use crate::test_kernel::{DATA, Use, classes, install, package_dir};

/// `NavigationKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Native\\Tests\\Fixtures\\Navigation\\NavigationKernel";

/// `NoteController::class`.
pub const NOTE_CONTROLLER: &str =
    "Symfony\\UX\\Native\\Tests\\Fixtures\\Navigation\\NoteController";

/// `NoteController`, as the container makes it.
#[derive(Debug)]
struct NoteController;

impl PhpObject for NoteController {
    fn class(&self) -> &str {
        NOTE_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["index", "new"].map(str::to_owned).to_vec()
    }
}

/// `$request->getSession()->getFlashBag()`, given to `f`.
fn with_flash_bag<T>(
    request: &Value,
    f: impl FnOnce(&dyn FlashBagInterface) -> T,
) -> StdResult<T, Throwable> {
    let request = as_request(request).expect("the request argument");
    let session = request
        .with_mut(Request::get_session)
        .map_err(|e| Arc::new(e) as Throwable)?;
    let flash_bag = session
        .as_flash_bag_aware()
        .expect("a session with a flash bag")
        .get_flash_bag()
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(f(flash_bag.as_ref()))
}

/// `index(Request $request)`.
fn index(arguments: &[Value]) -> StdResult<ControllerResult, Throwable> {
    let messages = with_flash_bag(&arguments[0], |flashes| {
        flashes.get("success", PhpArray::new())
    })?
    .map_err(|e| Arc::new(e) as Throwable)?;
    let messages: Vec<String> = messages
        .values()
        .filter_map(Value::to_php_string)
        .map(|message| message.to_string_lossy().into_owned())
        .collect();
    let response = Response::new(Some(messages.join("\n")), 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `new(Request $request, NativeNavigator $navigator)`.
fn new(arguments: &[Value]) -> StdResult<ControllerResult, Throwable> {
    with_flash_bag(&arguments[0], |flashes| {
        flashes.add("success", Value::from("Note created."))
    })?
    .map_err(|e| Arc::new(e) as Throwable)?;

    let response = NativeNavigatorObject::of(&arguments[1])
        .expect("the navigator argument")
        .redirect_or_to_route(HistoricalLocation::Refresh, "app_notes", PhpArray::new())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response.into())))
}

/// A method of `NoteController`.
fn method(
    name: &'static str,
    parameters: Vec<Parameter>,
    run: fn(&[Value]) -> StdResult<ControllerResult, Throwable>,
) -> Method {
    let unbound = Controller::new(move |_| {
        Err(Arc::new(Thrown::new(
            "Error",
            format!("Non-static method {NOTE_CONTROLLER}::{name}() cannot be called statically"),
            0,
        )) as Throwable)
    })
    .with_name(format!("{NOTE_CONTROLLER}::{name}"))
    .with_parameters(parameters);
    Method::new(name, unbound).with_this(move |_, arguments| run(arguments))
}

/// Declares the controllers' classes on this thread.
pub fn declare_controllers() {
    let request = || Parameter::new("request").typed("Symfony\\Component\\HttpFoundation\\Request");
    let mut classes = ControllerClasses::new();
    classes
        .declare_class(
            Class::new(NOTE_CONTROLLER)
                .with_method(method("index", vec![request()], index))
                .with_method(method(
                    "new",
                    vec![
                        request(),
                        Parameter::new("navigator").typed(NATIVE_NAVIGATOR),
                    ],
                    new,
                )),
        )
        .expect("NoteController");
    classes
        .declare_class(historical_location_controller::declare_class())
        .expect("HistoricalLocationController");
    program::declare(Program::new(classes, Registry::default()));
}

/// The project directory when PHP ran the kernel, for [`Use::Compile`].
pub const PHP_PROJECT_DIR: &str = "/tmp/ux_native_navigation";

/// `sys_get_temp_dir().'/ux_native_navigation'`.
fn project_dir() -> String {
    let dir = env::temp_dir().join("ux_native_navigation");
    fs::create_dir_all(&dir).expect("project directory");
    dir.to_string_lossy().replace('\\', "/")
}

/// `final class NavigationKernel extends Kernel { use MicroKernelTrait; }`.
pub struct NavigationKernel {
    classes: Arc<ClassRegistry>,
    r#use: Use,
}

impl MicroKernelSubclass for NavigationKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    /// The PHP extensions of the recording (`FrameworkExtension` enables
    /// sessions only with the session extension).
    fn platform(&self) -> Platform {
        Platform {
            extensions: DATA["extensions"]
                .as_array()
                .expect("extensions")
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_owned)
                .collect(),
        }
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(UxNativeBundle::at(package_dir())),
        ])
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(match self.r#use {
            Use::Compile => PHP_PROJECT_DIR.to_owned(),
            Use::Boot => project_dir(),
        })
    }

    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", self.get_project_dir(kernel)?))
    }

    fn get_log_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/logs", self.get_project_dir(kernel)?)))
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
                "test" => true,
                "secret" => "test",
                "http_method_override" => false,
                "session" => php_array!["storage_factory_id" => "session.storage.factory.mock_file"],
                "router" => php_array!["utf8" => true],
                // FrameworkBundle adds the same header to every response in debug mode
                "disallow_search_engine_index" => false,
            ],
            false,
        )?;

        container
            .services()?
            .set(Some(NOTE_CONTROLLER), None)?
            .autowire(true)?
            .tag("controller.service_arguments", PhpArray::new())?;
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> StdResult<(), ConfigError> {
        routes.import(
            format!("{}/config/routes.php", package_dir()),
            None,
            false,
            &Value::Null,
        )?;
        routes
            .add("app_notes", "/notes")?
            .controller(php_array![NOTE_CONTROLLER, "index"])?
            .methods(&["GET"])?;
        routes
            .add("app_note_new", "/notes/new")?
            .controller(php_array![NOTE_CONTROLLER, "new"])?
            .methods(&["POST"])?;
        Ok(())
    }

    fn register_php_files(&self, loader: &PhpFileLoader) {
        let dir = package_dir();
        for (path, file) in php_files_in(
            &format!("{dir}/config/services.php"),
            &format!("{dir}/config/debug.php"),
        ) {
            loader.register(&path, file);
        }
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new NavigationKernel($environment, $debug)`.
pub fn kernel(
    r#use: Use,
    environment: &str,
    debug: bool,
) -> Result<Arc<MicroAppKernel<NavigationKernel>>> {
    install();
    let mut classes = classes(r#use);
    let note_controller = classes
        .class(NOTE_CONTROLLER)
        .map_or_else(|| ClassMetadata::class(NOTE_CONTROLLER), |c| (*c).clone())
        .with_constructor(|_| Ok(Value::new_object(NoteController)));
    classes.add_class(note_controller);
    AbstractKernel::with_globals(
        environment,
        debug,
        Kernel::wrap(MicroKernel::new(NavigationKernel {
            classes: Arc::new(classes),
            r#use,
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
}

/// `NavigationTest`, whose `getKernelClass()` is `NavigationKernel`.
pub struct Hooks(&'static str);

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
        (class == KERNEL_CLASS).then(|| {
            let kernel: TestKernel = kernel(Use::Boot, environment, debug)?;
            Ok(kernel)
        })
    }
}

/// The `KernelTestCase` of the test class `class`.
pub fn kernel_test_case(class: &'static str) -> KernelTestCase<Hooks> {
    KernelTestCase::with_globals(Hooks(class), Arc::new(Mutex::new(Globals::new())))
}
