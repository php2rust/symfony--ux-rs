//! The constructors of the bundle's services, as the container makes
//! them, and the PHP values of those services.
//!
//! Each service is a PHP object that holds the Rust object behind it: an
//! autocompleter is an [`AutocompleterObject`] (with `reset()` for the
//! wrapped form autocompleters, which `kernel.reset` calls), the form
//! types and the type extension are symfony-form's service objects, and
//! the other services are [`ServiceObject`]s, whose `*_of()` functions
//! give the Rust object back.
//!
//! The controller's `__invoke(string $alias, Request $request)` is the
//! class [`declare_controller_classes`] gives the http-kernel program.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php_value::{Handle, Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind, Result as DiResult};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_form::dependency_injection::services::{
    Method as ServiceMethod, ServiceObject, extended_types, form_factory_of,
    form_type_extension_value, form_type_value,
};
use symfony_form::form_type_extension_interface::FormTypeExtensionInterface as _;
use symfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, REQUEST_CLASS, as_request,
};
use symfony_http_kernel::controller_resolver::{Class, Method};
use symfony_http_kernel::exception::Throwable;
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_translation_contracts::translator_object::TranslatorObject;

use crate::autocomplete_results_executor::{
    AutocompleteResultsExecutor, CLASS as RESULTS_EXECUTOR,
};
use crate::autocompleter_interface::{
    AUTOCOMPLETER_INTERFACE, Autocompleter, AutocompleterInterface, ENTITY_AUTOCOMPLETER_INTERFACE,
    EntityAutocompleterInterface, OPTIONS_AWARE_AUTOCOMPLETER_INTERFACE,
    OPTIONS_AWARE_ENTITY_AUTOCOMPLETER_INTERFACE,
};
use crate::autocompleter_registry::{
    AutocompleterFactory, AutocompleterRegistry, CLASS as AUTOCOMPLETER_REGISTRY,
};
use crate::checksum::checksum_calculator::{CLASS as CHECKSUM_CALCULATOR, ChecksumCalculator};
use crate::controller::autocomplete_controller::{
    AutocompleteController, CLASS as AUTOCOMPLETE_CONTROLLER, ENTITY_CLASS as ENTITY_CONTROLLER,
};
use crate::doctrine::doctrine_registry_wrapper::{
    CLASS as DOCTRINE_REGISTRY_WRAPPER, DoctrineRegistryWrapper,
};
use crate::doctrine::entity_metadata_factory::{
    CLASS as ENTITY_METADATA_FACTORY, EntityMetadataFactory,
};
use crate::doctrine::entity_search_util::{CLASS as ENTITY_SEARCH_UTIL, EntitySearchUtil};
use crate::form::autocomplete_choice_type::{AutocompleteChoiceType, CLASS as CHOICE_TYPE};
use crate::form::autocomplete_choice_type_extension::{
    AutocompleteChoiceTypeExtension, CLASS as CHOICE_TYPE_EXTENSION,
};
use crate::form::base_entity_autocomplete_type::{
    BaseEntityAutocompleteType, CLASS as BASE_ENTITY_TYPE,
};
use crate::form::wrapped_choice_type_autocompleter::{
    CLASS as WRAPPED_CHOICE, WrappedChoiceTypeAutocompleter,
};
use crate::form::wrapped_entity_type_autocompleter::{
    CLASS as WRAPPED_ENTITY, SharedPropertyAccessor, WrappedEntityTypeAutocompleter,
};
use crate::security::SecurityHelper;
use crate::url_generator::UrlGenerator;

/// `Symfony\Contracts\Service\ResetInterface`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

/// A `reset()` method.
type Reset = Arc<dyn Fn() + Send + Sync>;

/// An autocompleter service: a class that implements
/// `AutocompleterInterface` or `EntityAutocompleterInterface`.
pub struct AutocompleterObject {
    class: String,
    autocompleter: Autocompleter,
    reset: Option<Reset>,
}

impl fmt::Debug for AutocompleterObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutocompleterObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl AutocompleterObject {
    /// The autocompleter `autocompleter` of class `class`, as a value.
    #[must_use]
    pub fn value(class: impl Into<String>, autocompleter: Autocompleter) -> Value {
        Value::new_object(Self {
            class: class.into(),
            autocompleter,
            reset: None,
        })
    }

    /// The same, for a class that implements `ResetInterface`.
    #[must_use]
    pub fn resettable(
        class: impl Into<String>,
        autocompleter: Autocompleter,
        reset: impl Fn() + Send + Sync + 'static,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            autocompleter,
            reset: Some(Arc::new(reset)),
        })
    }
}

impl PhpObject for AutocompleterObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let options_aware = self.autocompleter.is_options_aware();
        let interface = match self.autocompleter {
            Autocompleter::Generic(_) => [
                Some(AUTOCOMPLETER_INTERFACE),
                options_aware.then_some(OPTIONS_AWARE_AUTOCOMPLETER_INTERFACE),
            ],
            Autocompleter::Entity(_) => [
                Some(ENTITY_AUTOCOMPLETER_INTERFACE),
                options_aware.then_some(OPTIONS_AWARE_ENTITY_AUTOCOMPLETER_INTERFACE),
            ],
        };
        class.eq_ignore_ascii_case(&self.class)
            || interface
                .iter()
                .flatten()
                .any(|i| i.eq_ignore_ascii_case(class))
            || (self.reset.is_some() && class.eq_ignore_ascii_case(RESET_INTERFACE))
    }

    fn methods(&self) -> Vec<String> {
        if self.reset.is_some() {
            vec!["reset".to_owned()]
        } else {
            Vec::new()
        }
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let reset = self.reset.as_ref()?;
        if !name.eq_ignore_ascii_case("reset") {
            return None;
        }
        reset();
        Some(Ok(Value::Null))
    }
}

/// The autocompleter a service value holds.
#[must_use]
pub fn autocompleter_of(value: &Value) -> Option<Autocompleter> {
    value
        .as_object()?
        .downcast_ref::<AutocompleterObject>()
        .map(|object| object.autocompleter.clone())
}

/// A value of a service of this crate, of class `class`, over `inner`.
fn service<T: Send + Sync + 'static>(class: &str, inner: T) -> Value {
    ServiceObject::value(class, &[], Arc::new(inner))
}

/// The Rust object of a service of this crate.
fn service_of<T: Clone + Send + Sync + 'static>(value: &Value) -> Option<T> {
    ServiceObject::<T>::of(value).map(|inner| (*inner).clone())
}

/// The results executor a service value holds.
#[must_use]
pub fn results_executor_of(value: &Value) -> Option<AutocompleteResultsExecutor> {
    service_of(value)
}

/// The entity metadata factory a service value holds.
#[must_use]
pub fn entity_metadata_factory_of(value: &Value) -> Option<EntityMetadataFactory> {
    service_of(value)
}

/// The entity search utility a service value holds.
#[must_use]
pub fn entity_search_util_of(value: &Value) -> Option<EntitySearchUtil> {
    service_of(value)
}

/// The autocompleter registry a service value holds.
#[must_use]
pub fn autocompleter_registry_of(value: &Value) -> Option<AutocompleterRegistry> {
    service_of(value)
}

/// The argument at `position` or named `name` (with or without `$`).
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .or_else(|| arguments.get(&Key::from(format!("${name}"))))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `new \TypeError(...)` for the argument `$name` (number `position`) of
/// `class`'s constructor.
fn type_error(class: &str, position: i64, name: &str, expected: &str, value: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            value.debug_type()
        ),
    )
}

/// A required argument that `of` turns into `T`.
fn required<T>(
    class: &str,
    arguments: &PhpArray,
    (position, name, expected): (i64, &str, &str),
    of: impl FnOnce(&Value) -> Option<T>,
) -> DiResult<T> {
    let value = argument(arguments, position, name);
    of(&value).ok_or_else(|| type_error(class, position, name, expected, &value))
}

/// A nullable argument that `of` turns into `T`.
fn nullable<T>(
    class: &str,
    arguments: &PhpArray,
    (position, name, expected): (i64, &str, &str),
    of: impl FnOnce(&Value) -> Option<T>,
) -> DiResult<Option<T>> {
    let value = argument(arguments, position, name);
    if value.is_null() {
        return Ok(None);
    }
    of(&value)
        .map(Some)
        .ok_or_else(|| type_error(class, position, name, &format!("?{expected}"), &value))
}

/// `UrlGeneratorInterface::class`.
const URL_GENERATOR_INTERFACE: &str =
    "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface";

/// The `$urlGenerator` argument.
fn url_generator(class: &str, arguments: &PhpArray, position: i64) -> DiResult<UrlGenerator> {
    required(
        class,
        arguments,
        (position, "urlGenerator", URL_GENERATOR_INTERFACE),
        |v| v.as_object().map(|_| UrlGenerator::new(v.clone())),
    )
}

/// The property accessor of a service value.
fn property_accessor_of(value: &Value) -> Option<SharedPropertyAccessor> {
    PropertyAccessorObject::of(value).map(|accessor| accessor as SharedPropertyAccessor)
}

/// `PropertyAccessorInterface::class`.
const PROPERTY_ACCESSOR_INTERFACE: &str =
    "Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface";

/// `TranslatorInterface::class`.
const TRANSLATOR_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatorInterface";

/// `new AutocompleterRegistry($autocompletersLocator, $routes)`.
fn new_autocompleter_registry(arguments: &PhpArray) -> DiResult<Value> {
    let locator = required(
        AUTOCOMPLETER_REGISTRY,
        arguments,
        (
            0,
            "autocompletersLocator",
            "Symfony\\Component\\DependencyInjection\\ServiceLocator",
        ),
        |v| {
            v.as_object()
                .filter(|o| o.downcast_ref::<ServiceLocator>().is_some())
                .map(|_| v.clone())
        },
    )?;
    let ids = locator
        .as_object()
        .and_then(|o| o.downcast_ref::<ServiceLocator>())
        .map_or_else(Vec::new, ServiceLocator::get_provided_services);

    let autocompleters = ids
        .into_iter()
        .map(|(alias, _)| {
            let locator = locator.clone();
            let id = alias.clone();
            let factory: AutocompleterFactory = Arc::new(move || {
                let service = locator
                    .as_object()
                    .and_then(|o| o.downcast_ref::<ServiceLocator>())
                    .ok_or_else(|| Thrown::new("Error", "the locator is gone", 0))?
                    .get(&id)
                    .map_err(|e| Thrown::new(e.class(), e.message(), 0))?;
                autocompleter_of(&service).ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        format!(
                            "{AUTOCOMPLETER_REGISTRY}::getAutocompleter(): Return value must be of type {AUTOCOMPLETER_INTERFACE}|{ENTITY_AUTOCOMPLETER_INTERFACE}|null, {} returned",
                            service.debug_type()
                        ),
                        0,
                    )
                })
            });
            (alias, factory)
        })
        .collect();
    let routes = match argument(arguments, 1, "routes") {
        Value::Null => HashMap::new(),
        Value::Array(routes) => routes
            .iter()
            .map(|(alias, route)| {
                (
                    String::from_utf8_lossy(&alias.bytes()).into_owned(),
                    route
                        .to_php_string()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .collect(),
        routes => {
            return Err(type_error(
                AUTOCOMPLETER_REGISTRY,
                1,
                "routes",
                "array",
                &routes,
            ));
        }
    };
    Ok(service(
        AUTOCOMPLETER_REGISTRY,
        AutocompleterRegistry::new(autocompleters, routes),
    ))
}

/// `new DoctrineRegistryWrapper($registry)`.
fn new_doctrine_registry_wrapper(arguments: &PhpArray) -> DiResult<Value> {
    let registry = nullable(
        DOCTRINE_REGISTRY_WRAPPER,
        arguments,
        (0, "registry", "Doctrine\\Persistence\\ManagerRegistry"),
        ManagerRegistryObject::of,
    )?;
    Ok(service(
        DOCTRINE_REGISTRY_WRAPPER,
        DoctrineRegistryWrapper::new(registry),
    ))
}

/// The `DoctrineRegistryWrapper` argument.
fn doctrine_wrapper_of(value: &Value) -> Option<DoctrineRegistryWrapper> {
    service_of(value)
}

/// `new EntityMetadataFactory($doctrine)`.
fn new_entity_metadata_factory(arguments: &PhpArray) -> DiResult<Value> {
    let doctrine = required(
        ENTITY_METADATA_FACTORY,
        arguments,
        (0, "doctrine", DOCTRINE_REGISTRY_WRAPPER),
        doctrine_wrapper_of,
    )?;
    Ok(service(
        ENTITY_METADATA_FACTORY,
        EntityMetadataFactory::new(doctrine),
    ))
}

/// `new EntitySearchUtil($metadataFactory)`.
fn new_entity_search_util(arguments: &PhpArray) -> DiResult<Value> {
    let factory = required(
        ENTITY_SEARCH_UTIL,
        arguments,
        (0, "metadataFactory", ENTITY_METADATA_FACTORY),
        entity_metadata_factory_of,
    )?;
    Ok(service(ENTITY_SEARCH_UTIL, EntitySearchUtil::new(factory)))
}

/// `new AutocompleteResultsExecutor($managerRegistry, $propertyAccessor,
/// $security, $translator)`.
fn new_results_executor(arguments: &PhpArray) -> DiResult<Value> {
    let class = RESULTS_EXECUTOR;
    let registry = nullable(
        class,
        arguments,
        (0, "managerRegistry", DOCTRINE_REGISTRY_WRAPPER),
        doctrine_wrapper_of,
    )?;
    let accessor = nullable(
        class,
        arguments,
        (1, "propertyAccessor", PROPERTY_ACCESSOR_INTERFACE),
        property_accessor_of,
    )?;
    let security = nullable(
        class,
        arguments,
        (2, "security", "Symfony\\Bundle\\SecurityBundle\\Security"),
        SecurityHelper::of,
    )?;
    let translator = nullable(
        class,
        arguments,
        (3, "translator", TRANSLATOR_INTERFACE),
        TranslatorObject::of,
    )?;
    Ok(service(
        class,
        AutocompleteResultsExecutor::new(registry.map(Arc::new), accessor, security, translator),
    ))
}

/// `new ChecksumCalculator($secret)`.
fn new_checksum_calculator(arguments: &PhpArray) -> DiResult<Value> {
    let secret = argument(arguments, 0, "secret");
    let secret = secret
        .to_php_string()
        .ok_or_else(|| type_error(CHECKSUM_CALCULATOR, 0, "secret", "string", &secret))?;
    Ok(ServiceObject::with_methods(
        CHECKSUM_CALCULATOR,
        &[],
        Arc::new(ChecksumCalculator::new(secret.as_bytes().to_vec())),
        CHECKSUM_CALCULATOR_METHODS,
    ))
}

/// The methods of the calculator that an application calls by name.
const CHECKSUM_CALCULATOR_METHODS: &[ServiceMethod<ChecksumCalculator>] =
    &[("calculateForArray", |calculator, arguments| {
        let [Value::Array(data), path, ..] = arguments else {
            return Err(Thrown::new(
                "TypeError",
                format!("{CHECKSUM_CALCULATOR}::calculateForArray() needs an array and a path"),
                0,
            ));
        };
        let path = path.to_php_string().unwrap_or_default();
        let checksum = calculator.calculate_for_array(data, path.as_bytes())?;
        Ok(checksum.into())
    })];

/// The `ChecksumCalculator` argument at `position`.
fn checksum_calculator(
    class: &str,
    arguments: &PhpArray,
    position: i64,
) -> DiResult<ChecksumCalculator> {
    required(
        class,
        arguments,
        (position, "checksumCalculator", CHECKSUM_CALCULATOR),
        service_of,
    )
}

/// `new AutocompleteController(...)` of class `class`.
fn new_controller(class: &'static str, arguments: &PhpArray) -> DiResult<Value> {
    let registry = required(
        class,
        arguments,
        (0, "autocompleteFieldRegistry", AUTOCOMPLETER_REGISTRY),
        autocompleter_registry_of,
    )?;
    let executor = required(
        class,
        arguments,
        (1, "autocompleteResultsExecutor", RESULTS_EXECUTOR),
        results_executor_of,
    )?;
    let url_generator = url_generator(class, arguments, 2)?;
    let checksum = checksum_calculator(class, arguments, 3)?;
    Ok(service(
        class,
        AutocompleteController::new(registry, executor, url_generator, checksum),
    ))
}

/// The `form type string` argument of a wrapped autocompleter.
fn form_type_string(class: &str, arguments: &PhpArray) -> DiResult<String> {
    let value = argument(arguments, 0, "formType");
    match &value {
        Value::String(s) => Ok(s.to_string_lossy().into_owned()),
        _ => Err(type_error(class, 0, "formType", "string", &value)),
    }
}

/// `FormFactoryInterface::class`.
const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";

/// `new WrappedEntityTypeAutocompleter($formType, $formFactory,
/// $metadataFactory, $propertyAccessor, $entitySearchUtil)`.
fn new_wrapped_entity(arguments: &PhpArray) -> DiResult<Value> {
    let class = WRAPPED_ENTITY;
    let form_type = form_type_string(class, arguments)?;
    let factory = required(
        class,
        arguments,
        (1, "formFactory", FORM_FACTORY_INTERFACE),
        form_factory_of,
    )?;
    let metadata = required(
        class,
        arguments,
        (2, "metadataFactory", ENTITY_METADATA_FACTORY),
        entity_metadata_factory_of,
    )?;
    let accessor = required(
        class,
        arguments,
        (3, "propertyAccessor", PROPERTY_ACCESSOR_INTERFACE),
        property_accessor_of,
    )?;
    let search = required(
        class,
        arguments,
        (4, "entitySearchUtil", ENTITY_SEARCH_UTIL),
        entity_search_util_of,
    )?;
    let autocompleter = Arc::new(WrappedEntityTypeAutocompleter::new(
        &form_type, factory, metadata, accessor, search,
    ));
    let reset = Arc::clone(&autocompleter);
    Ok(AutocompleterObject::resettable(
        class,
        Autocompleter::Entity(autocompleter as Arc<dyn EntityAutocompleterInterface>),
        move || reset.reset(),
    ))
}

/// `new WrappedChoiceTypeAutocompleter($formType, $formFactory)`.
fn new_wrapped_choice(arguments: &PhpArray) -> DiResult<Value> {
    let class = WRAPPED_CHOICE;
    let form_type = form_type_string(class, arguments)?;
    let factory = required(
        class,
        arguments,
        (1, "formFactory", FORM_FACTORY_INTERFACE),
        form_factory_of,
    )?;
    let autocompleter = Arc::new(WrappedChoiceTypeAutocompleter::new(&form_type, factory));
    let reset = Arc::clone(&autocompleter);
    Ok(AutocompleterObject::resettable(
        class,
        Autocompleter::Generic(autocompleter as Arc<dyn AutocompleterInterface>),
        move || reset.reset(),
    ))
}

/// `new BaseEntityAutocompleteType($urlGenerator)`.
fn new_base_entity_type(arguments: &PhpArray) -> DiResult<Value> {
    let url_generator = url_generator(BASE_ENTITY_TYPE, arguments, 0)?;
    Ok(form_type_value(Arc::new(BaseEntityAutocompleteType::new(
        url_generator,
    ))))
}

/// `new AutocompleteChoiceType($urlGenerator)`.
fn new_choice_type(arguments: &PhpArray) -> DiResult<Value> {
    let url_generator = url_generator(CHOICE_TYPE, arguments, 0)?;
    Ok(form_type_value(Arc::new(AutocompleteChoiceType::new(
        url_generator,
    ))))
}

/// `new AutocompleteChoiceTypeExtension($checksumCalculator,
/// $translator)`.
fn new_choice_type_extension(arguments: &PhpArray) -> DiResult<Value> {
    let class = CHOICE_TYPE_EXTENSION;
    let checksum = checksum_calculator(class, arguments, 0)?;
    let translator = nullable(
        class,
        arguments,
        (1, "translator", TRANSLATOR_INTERFACE),
        TranslatorObject::of,
    )?;
    Ok(form_type_extension_value(Arc::new(
        AutocompleteChoiceTypeExtension::new(checksum, translator),
    )))
}

/// A class's Rust constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Gives the package's service classes their Rust constructors (the
/// metadata the registry already has, recorded from PHP, is kept), and
/// the type extension its static `getExtendedTypes()`.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 13] = [
        (AUTOCOMPLETER_REGISTRY, new_autocompleter_registry),
        (DOCTRINE_REGISTRY_WRAPPER, new_doctrine_registry_wrapper),
        (ENTITY_METADATA_FACTORY, new_entity_metadata_factory),
        (ENTITY_SEARCH_UTIL, new_entity_search_util),
        (RESULTS_EXECUTOR, new_results_executor),
        (CHECKSUM_CALCULATOR, new_checksum_calculator),
        (AUTOCOMPLETE_CONTROLLER, |a| {
            new_controller(AUTOCOMPLETE_CONTROLLER, a)
        }),
        (ENTITY_CONTROLLER, |a| new_controller(ENTITY_CONTROLLER, a)),
        (WRAPPED_ENTITY, new_wrapped_entity),
        (WRAPPED_CHOICE, new_wrapped_choice),
        (BASE_ENTITY_TYPE, new_base_entity_type),
        (CHOICE_TYPE, new_choice_type),
        (CHOICE_TYPE_EXTENSION, new_choice_type_extension),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
    let extension = AutocompleteChoiceTypeExtension::new(ChecksumCalculator::new(""), None);
    extended_types(
        registry,
        CHOICE_TYPE_EXTENSION,
        &extension.get_extended_types(),
    );
}

/// `new \TypeError(...)` for an argument of `__invoke()`.
fn controller_type_error(
    class: &str,
    position: usize,
    name: &str,
    expected: &str,
    value: &Value,
) -> Throwable {
    Arc::new(Thrown::new(
        "TypeError",
        format!(
            "{class}::__invoke(): Argument #{position} (${name}) must be of type {expected}, {} given",
            value.debug_type()
        ),
        0,
    ))
}

/// The controller class `class` with its `__invoke(string $alias,
/// Request $request)` method.
fn controller_class(class: &'static str) -> Class {
    let unbound = Controller::new(move |_| {
        Err(Arc::new(Thrown::new(
            "Error",
            format!("Non-static method {class}::__invoke() cannot be called statically"),
            0,
        )) as Throwable)
    })
    .with_name(format!("{class}::__invoke"))
    .with_parameters(vec![
        Parameter::new("alias").typed("string"),
        Parameter::new("request").typed(REQUEST_CLASS),
    ]);
    Class::new(class).with_method(Method::new("__invoke", unbound).with_this(
        move |this, arguments| {
            let controller = service_of::<AutocompleteController>(this).ok_or_else(|| {
                Arc::new(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::__invoke()", this.debug_type()),
                    0,
                )) as Throwable
            })?;
            let alias = arguments.first().cloned().unwrap_or(Value::Null);
            let alias = alias
                .to_php_string()
                .filter(|_| !alias.is_null() && !matches!(alias, Value::Array(_)))
                .ok_or_else(|| controller_type_error(class, 1, "alias", "string", &alias))?;
            let request = arguments.get(1).cloned().unwrap_or(Value::Null);
            let handle = as_request(&request).ok_or_else(|| {
                controller_type_error(class, 2, "request", REQUEST_CLASS, &request)
            })?;
            // the request stays unlocked while the autocompleter runs: it
            // reads the current request from the request stack
            let response = controller.invoke(&alias.to_string_lossy(), &handle)?;
            Ok(ControllerResult::Response(Handle::new(response)))
        },
    ))
}

/// The controller classes (`AutocompleteController` and the deprecated
/// `EntityAutocompleteController`), for the http-kernel program.
#[must_use]
pub fn declare_controller_classes() -> [Class; 2] {
    [
        controller_class(AUTOCOMPLETE_CONTROLLER),
        controller_class(ENTITY_CONTROLLER),
    ]
}
