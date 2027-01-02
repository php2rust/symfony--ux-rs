//! The services of `UXCssBundle` as PHP objects, and the constructors that
//! the container calls.
//!
//! A service without methods for another package is a [`ServiceObject`]:
//! [`service_of`] gives its Rust value.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared, as PHP shares objects"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, Implementation, MethodMetadata,
};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject, RuntimeObject};
use twig::extension::Extension;
use twig::interpreter::functions;
use twig::named_functions;
use twig::runtime_loader::Runtime;

use crate::cache_warmer::stylesheet_cache_warmer::{
    CLASS as STYLESHEET_CACHE_WARMER, StylesheetCacheWarmer,
};
use crate::css_generator::CssGenerator;
use crate::dumper::stylesheet_dumper::{
    CLASS as STYLESHEET_DUMPER, StylesheetDumper, StylesheetDumperOptions,
};
use crate::dumper::template_scanner::{CLASS as TEMPLATE_SCANNER, TemplateScanner};
use crate::engine::Engine;
use crate::engine::class_name_generator::{ClassNameGenerator, ClassNameTables};
use crate::event_listener::stylesheet_listener::{
    CLASS as STYLESHEET_LISTENER, StylesheetListener,
};
use crate::exception::Error;
use crate::twig::css_extension::{CLASS as CSS_EXTENSION, CssExtension};
use crate::twig::css_node_visitor::{CLASS as CSS_NODE_VISITOR, CssNodeVisitor, ServiceClosure};
use crate::twig::css_runtime::{CLASS as CSS_RUNTIME, CssRuntime};
use crate::validation::StyleValidator;

/// `ClassNameGenerator::class`.
pub const CLASS_NAME_GENERATOR: &str = "Symfony\\UX\\Css\\Engine\\ClassNameGenerator";
/// `Engine::class`.
pub const ENGINE: &str = "Symfony\\UX\\Css\\Engine\\Engine";
/// `StaticCss::class`.
pub const STATIC_CSS: &str = "Symfony\\UX\\Css\\Engine\\StaticCss";
/// `CssGenerator::class`.
pub const CSS_GENERATOR: &str = "Symfony\\UX\\Css\\CssGenerator";
/// `StyleValidator::class`.
pub const STYLE_VALIDATOR: &str = "Symfony\\UX\\Css\\Validation\\StyleValidator";

/// `(string) $value`.
pub(crate) fn text(value: &Value) -> String {
    let text = value.to_php_string().unwrap_or_default();
    text.to_string_lossy().into_owned()
}

/// The exception of the package, as the container throws it.
pub(crate) fn di_error(error: &Error) -> DiError {
    DiError::new(
        ErrorKind::Other(error.class().to_owned()),
        error.message().to_owned(),
    )
}

/// A service of the package.
pub struct ServiceObject<T> {
    class: &'static str,
    service: Arc<T>,
}

impl<T> fmt::Debug for ServiceObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.class)
    }
}

impl<T: Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

fn object<T: Send + Sync + 'static>(class: &'static str, service: T) -> Value {
    Value::new_object(ServiceObject {
        class,
        service: Arc::new(service),
    })
}

/// The Rust value of a [`ServiceObject`].
#[must_use]
pub fn service_of<T: Send + Sync + 'static>(value: &Value) -> Option<Arc<T>> {
    let object = value.as_object()?.downcast_ref::<ServiceObject<T>>()?;
    Some(Arc::clone(&object.service))
}

/// The arguments of a constructor.
struct Arguments<'a> {
    class: &'static str,
    arguments: &'a PhpArray,
}

impl Arguments<'_> {
    fn get(&self, position: i64) -> Value {
        let argument = self.arguments.get(&Key::Int(position));
        argument.cloned().unwrap_or_default()
    }

    fn array(&self, position: i64) -> PhpArray {
        match self.get(position) {
            Value::Array(array) => array,
            _ => PhpArray::new(),
        }
    }

    fn text(&self, position: i64) -> String {
        text(&self.get(position))
    }

    fn nullable_text(&self, position: i64) -> Option<String> {
        let value = self.get(position);
        (!value.is_null()).then(|| text(&value))
    }

    /// The names of a list, or the values of a map of texts.
    fn texts(&self, position: i64) -> Vec<String> {
        self.array(position).values().map(text).collect()
    }

    fn type_error(&self, position: i64, type_: &str) -> DiError {
        DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #{} must be of type {type_}, {} given",
                self.class,
                position + 1,
                self.get(position).debug_type()
            ),
        )
    }

    fn service<T: Send + Sync + 'static>(&self, position: i64, type_: &str) -> DiResult<Arc<T>> {
        service_of(&self.get(position)).ok_or_else(|| self.type_error(position, type_))
    }

    fn twig(&self, position: i64) -> DiResult<Arc<EnvironmentObject>> {
        EnvironmentObject::of(&self.get(position))
            .ok_or_else(|| self.type_error(position, "Twig\\Environment"))
    }

    /// A `service_closure()`.
    fn closure<T: Send + Sync + 'static>(&self, position: i64) -> ServiceClosure<T> {
        let closure = self.get(position);
        Box::new(move || {
            let service = invoke(&closure).map_err(|thrown| Error::Thrown {
                class: thrown.class,
                message: thrown.message.to_string_lossy().into_owned(),
            })?;
            service_of(&service)
                .ok_or_else(|| Error::type_error("The closure gives another service."))
        })
    }
}

/// `$closure()`.
fn invoke(closure: &Value) -> Result<Value, Thrown> {
    Closure::from_value(closure).map_or_else(
        || call(closure, "__invoke"),
        |closure| {
            closure
                .invoke(&[])
                .map_err(|error| Thrown::new(error.class(), error.message(), error.code()))
        },
    )
}

fn call(object: &Value, method: &str) -> Result<Value, Thrown> {
    object
        .as_object()
        .and_then(|object| object.call_method(method, &[]))
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!(
                    "Call to a member function {method}() on {}",
                    object.debug_type()
                ),
                0,
            ))
        })
}

/// The class names or shorthands: a map of texts.
fn text_map(array: &PhpArray) -> impl Iterator<Item = (String, String)> + '_ {
    array.iter().map(|(key, value)| {
        let key = String::from_utf8_lossy(&key.bytes()).into_owned();
        (key, text(value))
    })
}

/// `new ClassNameGenerator(...)`.
#[expect(clippy::unnecessary_wraps, reason = "the signature of a constructor")]
fn new_class_name_generator(arguments: &Arguments<'_>) -> DiResult<Value> {
    let tables = ClassNameTables {
        class_names: text_map(&arguments.array(0)).collect(),
        shorthands: text_map(&arguments.array(1)).collect(),
        condition_names: arguments.texts(2).into_iter().collect(),
        breakpoint_keys: arguments.texts(3),
        separator: arguments.nullable_text(4).unwrap_or_else(|| "_".to_owned()),
        prefix: arguments.text(5),
    };
    Ok(object(arguments.class, ClassNameGenerator::new(tables)))
}

/// The arguments of `ClassNameGenerator`: `array_values($generator->toArray())`.
pub(crate) fn class_name_generator_arguments(generator: &ClassNameGenerator) -> PhpArray {
    let tables = generator.tables();
    let map = |map: &indexmap::IndexMap<String, String>| {
        let items = map
            .iter()
            .map(|(key, value)| (Key::from_bytes(key.as_bytes()), Value::from(value.as_str())));
        Value::Array(items.collect())
    };
    let list = |items: &mut dyn Iterator<Item = &String>| {
        Value::Array(PhpArray::list(items.map(|item| Value::from(item.as_str()))))
    };
    PhpArray::list([
        map(&tables.class_names),
        map(&tables.shorthands),
        list(&mut tables.condition_names.iter()),
        list(&mut tables.breakpoint_keys.iter()),
        Value::from(tables.separator.as_str()),
        Value::from(tables.prefix.as_str()),
    ])
}

fn new_css_generator(arguments: &Arguments<'_>) -> DiResult<Value> {
    let generator = CssGenerator::new(arguments.service(0, ENGINE)?);
    Ok(object(arguments.class, generator))
}

fn new_style_validator(arguments: &Arguments<'_>) -> DiResult<Value> {
    let validator = StyleValidator::new(arguments.service(0, ENGINE)?)
        .strict_tokens(arguments.get(1).is_truthy())
        .strict_property_values(arguments.get(2).is_null() || arguments.get(2).is_truthy());
    Ok(object(arguments.class, validator))
}

/// `new StaticCss($engine)`: its styles only need the engine.
fn new_static_css(arguments: &Arguments<'_>) -> DiResult<Value> {
    Ok(Value::new_object(ServiceObject::<Engine> {
        class: arguments.class,
        service: arguments.service(0, ENGINE)?,
    }))
}

fn new_css_runtime(arguments: &Arguments<'_>) -> DiResult<Value> {
    let validator = arguments.get(1);
    let runtime = CssRuntime::new(
        arguments.service(0, CLASS_NAME_GENERATOR)?,
        (!validator.is_null()).then(|| arguments.closure(1)),
        arguments.nullable_text(2).map(Into::into),
        logger_of(&arguments.get(3)),
    );
    let service = object(arguments.class, runtime.clone());
    let make = move || {
        let runtime: Runtime = Rc::new(runtime.clone());
        Ok(runtime)
    };
    Ok(match service {
        Value::Object(object) => RuntimeObject::with_object(arguments.class, make, object),
        _ => RuntimeObject::value(arguments.class, make),
    })
}

#[expect(clippy::unnecessary_wraps, reason = "the signature of a constructor")]
fn new_css_node_visitor(arguments: &Arguments<'_>) -> DiResult<Value> {
    let visitor = CssNodeVisitor::new(arguments.closure(0), arguments.closure(1));
    Ok(object(arguments.class, visitor))
}

fn new_css_extension(arguments: &Arguments<'_>) -> DiResult<Value> {
    let visitor: Arc<CssNodeVisitor> = arguments.service(0, CSS_NODE_VISITOR)?;
    Ok(ExtensionObject::value(arguments.class, move || {
        let extension: Rc<dyn Extension> = Rc::new(CssExtension::new((*visitor).clone()));
        Ok(extension)
    }))
}

fn new_template_scanner(arguments: &Arguments<'_>) -> DiResult<Value> {
    let visitor: Arc<CssNodeVisitor> = arguments.service(1, CSS_NODE_VISITOR)?;
    let scanner = TemplateScanner::new(arguments.twig(0)?, (*visitor).clone());
    Ok(object(arguments.class, scanner))
}

fn new_stylesheet_dumper(arguments: &Arguments<'_>) -> DiResult<Value> {
    let templates = arguments.get(3);
    let static_css = arguments.get(7);
    let dumper = StylesheetDumper::new(StylesheetDumperOptions {
        scanner: arguments.service(0, TEMPLATE_SCANNER)?,
        generator: arguments.service(1, CSS_GENERATOR)?,
        twig: arguments.twig(2)?,
        templates: Box::new(move || {
            let names = call(&invoke(&templates)?, "getIterator")?;
            let names = names
                .as_array()
                .map(|names| names.values().map(text).collect());
            Ok(names.unwrap_or_default())
        }),
        index_file: arguments.text(4),
        stylesheet_file: arguments.text(5),
        debug: arguments.get(6).is_truthy(),
        static_css: service_of(&static_css),
        static_rules: arguments.array(8),
        classes_file: arguments.nullable_text(9),
        config_hash: arguments.text(10),
    });
    Ok(object(arguments.class, dumper))
}

fn new_stylesheet_cache_warmer(arguments: &Arguments<'_>) -> DiResult<Value> {
    let warmer = StylesheetCacheWarmer::new(arguments.service(0, STYLESHEET_DUMPER)?);
    Ok(Value::new_object(warmer))
}

fn new_stylesheet_listener(arguments: &Arguments<'_>) -> DiResult<Value> {
    let listener = StylesheetListener::new(arguments.service(0, STYLESHEET_DUMPER)?);
    Ok(CallableObject::new(Arc::new(listener)).into_value())
}

type Constructor = fn(&Arguments<'_>) -> DiResult<Value>;

const CONSTRUCTORS: [(&str, Constructor); 11] = [
    (CLASS_NAME_GENERATOR, new_class_name_generator),
    (CSS_GENERATOR, new_css_generator),
    (STYLE_VALIDATOR, new_style_validator),
    (STATIC_CSS, new_static_css),
    (CSS_RUNTIME, new_css_runtime),
    (CSS_NODE_VISITOR, new_css_node_visitor),
    (CSS_EXTENSION, new_css_extension),
    (TEMPLATE_SCANNER, new_template_scanner),
    (STYLESHEET_DUMPER, new_stylesheet_dumper),
    (STYLESHEET_CACHE_WARMER, new_stylesheet_cache_warmer),
    (STYLESHEET_LISTENER, new_stylesheet_listener),
];

/// Gives the classes of the package their Rust constructors, and `Engine`
/// its factory `fromProjectConfig()`.
pub fn register_classes(registry: &mut ClassRegistry) {
    // The build script includes the file of the extension without the
    // runtime, so the extension cannot give this list itself.
    functions::add(named_functions!(
        "::symfony_ux_css::twig::css_runtime",
        crate::twig::css_runtime,
        [
            css_function,
            cva_function,
            class_list_function,
            append_function,
            printed_function,
            compiled_cva_function,
        ]
    ));
    let metadata = |registry: &ClassRegistry, class: &str| {
        registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |class| (*class).clone())
    };
    for (class, constructor) in CONSTRUCTORS {
        let metadata = metadata(registry, class)
            .with_constructor(move |arguments| constructor(&Arguments { class, arguments }));
        registry.add_class(metadata);
    }

    let mut engine = metadata(registry, ENGINE);
    let from_project_config = Implementation::new(|arguments| {
        let arguments = Arguments {
            class: ENGINE,
            arguments,
        };
        Ok(object(
            ENGINE,
            Engine::from_project_config(&arguments.array(0)),
        ))
    });
    let name = "fromProjectConfig";
    if !engine.methods.iter().any(|method| method.name == name) {
        engine.methods.push(MethodMetadata {
            is_static: true,
            ..MethodMetadata::public(name)
        });
    }
    for method in &mut engine.methods {
        if method.name == name {
            method.implementation = Some(from_project_config.clone());
        }
    }
    registry.add_class(engine);
}
