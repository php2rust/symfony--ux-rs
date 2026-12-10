//! The constructors of the package's Twig services.
//!
//! A booted container calls them: `.ux_icons.twig_icon_runtime` (`UXIconRuntime`), the
//! `UXIconExtension` the `twig` service adds, and
//! `.ux_icons.template_icon_finder` (`TemplateIconFinder`), which reads
//! the paths of the `twig` service's loader. They are twig-bridge
//! services, so that each thread's environment makes its own extension
//! and runtime; the runtime service also has the PHP methods `render()`
//! and `renderIcon()`, which `ComponentRuntime` calls for `<twig:ux:icon>`.
//! With the feature `twig-component`, [`register_component_class`]
//! declares `UXIconComponent` to ux-twig-component's
//! `ComponentProperties`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions and runtimes (Rc); services are shared (Arc)"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_twig_bridge::service::{ExtensionObject, RuntimeObject};
use twig::extension::Extension;
use twig::runtime_loader::Runtime;

use super::service_objects::{IconRendererObject, argument, object_argument, text, thrown};
use crate::exception::Error;
use crate::finder::template_icon_finder::{CLASS as TEMPLATE_ICON_FINDER, TemplateIconFinder};
use crate::icon_finder_interface::IconFinderInterface;
use crate::icon_renderer_interface::IconRendererInterface;
use crate::twig::ux_icon_extension::{EXTENSION, UXIconExtension};
use crate::twig::ux_icon_runtime::{CLASS, NotFound, UXIconRuntime};

/// `Twig\Loader\FilesystemLoader`.
const FILESYSTEM_LOADER: &str = "Twig\\Loader\\FilesystemLoader";
/// `Twig\Loader\ChainLoader`.
const CHAIN_LOADER: &str = "Twig\\Loader\\ChainLoader";
/// `Symfony\UX\Icons\IconFinderInterface`.
const ICON_FINDER_INTERFACE: &str = "Symfony\\UX\\Icons\\IconFinderInterface";

/// `Symfony\UX\Icons\Twig\UXIconComponent`.
pub const UX_ICON_COMPONENT: &str = "Symfony\\UX\\Icons\\Twig\\UXIconComponent";

/// The container's `IconRenderer` service, as the runtime's renderer.
struct ServiceIconRenderer(Object);

impl IconRendererInterface for ServiceIconRenderer {
    fn render_icon(&self, name: &str, attributes: &PhpArray) -> Result<String, Error> {
        self.0.downcast_ref::<IconRendererObject>().map_or_else(
            || {
                Err(Error::Thrown {
                    class: "LogicException".to_owned(),
                    message: format!(
                        "The Rust UXIconRuntime takes an IconRenderer service, {} given.",
                        self.0.class()
                    ),
                    runtime: false,
                })
            },
            |renderer| renderer.renderer().render_icon(name, attributes),
        )
    }
}

/// The container's logger service, as the runtime's logger.
struct ServiceLogger(Arc<dyn LoggerInterface>);

impl LoggerInterface for ServiceLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.0.log(level, message, context);
    }
}

/// The constructor arguments of a `UXIconRuntime` service.
#[derive(Clone)]
struct RuntimeArguments {
    renderer: Object,
    not_found: NotFound,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl RuntimeArguments {
    fn runtime(&self) -> UXIconRuntime {
        UXIconRuntime::new(
            Box::new(ServiceIconRenderer(self.renderer.clone())),
            self.not_found,
            self.logger
                .clone()
                .map(|logger| Box::new(ServiceLogger(logger)) as Box<dyn LoggerInterface>),
        )
    }
}

/// The `UXIconRuntime` service's PHP methods.
#[derive(Debug)]
struct UXIconRuntimeObject(UXIconRuntime);

impl PhpObject for UXIconRuntimeObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [CLASS, "Twig\\Extension\\RuntimeExtensionInterface"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["renderIcon".to_owned(), "render".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let array = |i: usize| match arguments.get(i) {
            Some(Value::Array(array)) => array.clone(),
            _ => PhpArray::new(),
        };
        let result = match name.to_ascii_lowercase().as_str() {
            "rendericon" => {
                let name = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_default(|name| name.to_string_lossy().into_owned());
                self.0.render_icon(&name, &array(1))
            }
            "render" => self.0.render(&array(0)),
            _ => return None,
        };
        Some(
            result
                .map(|svg| Value::String(PhpString::from(svg)))
                .map_err(|e| Thrown::new(e.class(), PhpString::from(e.message()), 0)),
        )
    }
}

/// `new UXIconRuntime($iconRenderer, $ignoreNotFound, $logger)`.
fn new_ux_icon_runtime(arguments: &PhpArray) -> DiResult<Value> {
    let argument = |i: i64| arguments.get(&Key::Int(i)).cloned().unwrap_or_default();
    let Value::Object(renderer) = argument(0) else {
        return Err(DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{CLASS}::__construct(): Argument #1 ($iconRenderer) must be of type Symfony\\UX\\Icons\\IconRendererInterface, {} given",
                argument(0).debug_type()
            ),
        ));
    };
    let arguments = RuntimeArguments {
        renderer,
        not_found: if argument(1).is_truthy() {
            NotFound::Ignore
        } else {
            NotFound::Throw
        },
        logger: logger_of(&argument(2)),
    };
    let object = Arc::new(UXIconRuntimeObject(arguments.runtime()));
    Ok(RuntimeObject::with_object(
        CLASS,
        move || {
            let runtime: Runtime = Rc::new(arguments.runtime());
            Ok(runtime)
        },
        object,
    ))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the Twig services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 3] = [
        (CLASS, new_ux_icon_runtime),
        (TEMPLATE_ICON_FINDER, new_template_icon_finder),
        (EXTENSION, |_| {
            Ok(ExtensionObject::value(EXTENSION, || {
                let extension: Rc<dyn Extension> = Rc::new(UXIconExtension);
                Ok(extension)
            }))
        }),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
    #[cfg(feature = "twig-component")]
    register_component_class();
}

/// `$object->$method(...$arguments)`, `null` when it fails.
fn call(object: &Object, method: &str, arguments: &[Value]) -> Value {
    match object.call_method(method, arguments) {
        Some(Ok(value)) => value,
        _ => Value::Null,
    }
}

/// The values of a PHP array.
fn list(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(array) => array.values().cloned().collect(),
        _ => Vec::new(),
    }
}

/// What `templateFiles($loader)` reads: the paths of each
/// `FilesystemLoader` (`getPaths()`, then `getPaths($namespace)` of each
/// namespace), and those of each loader of a `ChainLoader`.
fn loader_paths(loader: &Value, directories: &mut Vec<Vec<String>>) {
    let Value::Object(loader) = loader else {
        return;
    };
    if loader.instance_of(FILESYSTEM_LOADER) {
        let mut paths: Vec<String> = list(&call(loader, "getPaths", &[]))
            .iter()
            .map(text)
            .collect();
        for namespace in list(&call(loader, "getNamespaces", &[])) {
            paths.extend(
                list(&call(loader, "getPaths", &[namespace]))
                    .iter()
                    .map(text),
            );
        }
        directories.push(paths);
    }
    if loader.instance_of(CHAIN_LOADER) {
        for loader in list(&call(loader, "getLoaders", &[])) {
            loader_paths(&loader, directories);
        }
    }
}

/// The `TemplateIconFinder` service.
struct TemplateIconFinderObject(TemplateIconFinder);

impl fmt::Debug for TemplateIconFinderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(TEMPLATE_ICON_FINDER)
    }
}

impl PhpObject for TemplateIconFinderObject {
    fn class(&self) -> &str {
        TEMPLATE_ICON_FINDER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [TEMPLATE_ICON_FINDER, ICON_FINDER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["icons".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("icons") {
            return None;
        }
        Some(
            self.0
                .icons()
                .map(|name| name.map(Value::from))
                .collect::<Result<Vec<_>, _>>()
                .map(|names| Value::Array(PhpArray::list(names)))
                .map_err(|e| thrown(&e)),
        )
    }
}

/// `new TemplateIconFinder($twig, $iconDirectory)`: the loader of the
/// `twig` service is read on each `icons()`, as PHP reads it.
fn new_template_icon_finder(arguments: &PhpArray) -> DiResult<Value> {
    let twig = object_argument(
        arguments,
        TEMPLATE_ICON_FINDER,
        0,
        "twig",
        "Twig\\Environment",
    )?;
    let icon_directory = argument(arguments, 1, "iconDirectory").map_or_default(|v| text(&v));
    let templates = Box::new(move || {
        let mut directories = Vec::new();
        loader_paths(&call(&twig, "getLoader", &[]), &mut directories);
        directories
    });
    Ok(Value::Object(new_object(TemplateIconFinderObject(
        TemplateIconFinder::new(templates, icon_directory),
    ))))
}

/// `UXIconComponent` (`public string $name;`), as reflection reads it.
#[cfg(feature = "twig-component")]
pub fn register_component_class() {
    use php_value::reflection::{ClassInfo, PropertyInfo};
    use symfony_ux_twig_component::attribute::ComponentClass;
    use symfony_ux_twig_component::dependency_injection::service_objects;

    let mut info = ClassInfo::new(UX_ICON_COMPONENT);
    let mut name = PropertyInfo::new("name");
    UX_ICON_COMPONENT.clone_into(&mut name.class);
    info.properties.push(name);
    service_objects::register_component_class(ComponentClass::new(info));
}
