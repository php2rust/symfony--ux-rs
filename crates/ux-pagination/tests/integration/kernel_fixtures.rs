//! The services of `UXPaginationTestKernel` that are test classes:
//! `TestPaginationController`, `NamedPaginatorConsumer`, and the live
//! components `LivePaginationComponent` and
//! `LiveAutoRoutePaginationComponent` (which use
//! `ComponentWithPaginationTrait` and `DefaultActionTrait`). Their
//! classes are the recorded ones; their objects and method bodies are
//! here, and [`declare()`] gives the request handling their controller
//! methods.
//!
//! Upstream: symfony/ux-pagination tests/Integration/UXPaginationIntegrationTest.php tests/Fixtures/LivePaginationComponent.php tests/Fixtures/LiveAutoRoutePaginationComponent.php

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use core::result::Result as StdResult;
use std::fmt;
use std::sync::{Arc, Mutex};

use php_value::constants::Registry;
use php_value::object::Closure;
use php_value::ops::to_int;
use php_value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php_value::value::new_object;
use php_value::vectors::decode;
use php_value::{Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use serde_json::Value as Json;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry as Program, Method};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::program;
use symfony_type_info::class_table;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::LiveProp;
use symfony_ux_live_component::controller::batch_action_controller;
use symfony_ux_live_component::metadata::live_component_metadata_factory::register_live_component_class;
use symfony_ux_pagination::dependency_injection::service_objects::PaginatorObject;
use symfony_ux_pagination::live_component::component_with_pagination_trait::{
    POST_MOUNT, pagination_link_attributes, with_trait_attributes,
};
use symfony_ux_pagination::live_component::{ComponentWithPaginationTrait, PaginationState};
use symfony_ux_pagination::{PaginationBuilder, Paginator, Result};
use symfony_ux_twig_component::attribute::ComponentClass;
use symfony_ux_twig_component::attribute::post_mount::PostMount;
use symfony_ux_twig_component::dependency_injection::service_objects::register_component_class;

use crate::test_kernel::{
    DATA, LIVE_AUTO_ROUTE_PAGINATION_COMPONENT, LIVE_PAGINATION_COMPONENT,
    NAMED_PAGINATOR_CONSUMER, TEST_PAGINATION_CONTROLLER,
};

/// The recorded class `name`.
fn recorded(name: &str) -> &'static Json {
    DATA["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .find(|class| class["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("{name} was not recorded"))
}

/// The visibility of a recorded member.
fn visibility(json: &Json) -> Visibility {
    match json["visibility"].as_str() {
        Some("private") => Visibility::Private,
        Some("protected") => Visibility::Protected,
        _ => Visibility::Public,
    }
}

/// The recorded class `name`, as reflection sees it.
fn class_info(name: &str) -> ClassInfo {
    let json = recorded(name);
    let mut info = ClassInfo::new(name);
    for method in json["methods"].as_array().into_iter().flatten() {
        let mut info_method = MethodInfo::new(method["name"].as_str().expect("method name"));
        if let Some(ty) = method["return"].as_str() {
            info_method = info_method.returns(ty);
        }
        info_method.visibility = visibility(method);
        for parameter in method["parameters"].as_array().into_iter().flatten() {
            let mut info_parameter =
                ParameterInfo::new(parameter["name"].as_str().expect("parameter name"));
            if let Some(ty) = parameter["type"].as_str() {
                info_parameter = info_parameter.typed(ty);
            }
            info_method = info_method.parameter(info_parameter);
        }
        info = info.method(info_method);
    }
    for property in json["properties"].as_array().into_iter().flatten() {
        let mut info_property =
            PropertyInfo::new(property["name"].as_str().expect("property name"))
                .visibility(visibility(property));
        if let Some(ty) = property["type"].as_str() {
            info_property = info_property.typed(ty);
        }
        if !property["default"].is_null() {
            info_property = info_property
                .default_value(decode(&property["default"]).expect("property default"));
        }
        name.clone_into(&mut info_property.class);
        info = info.property(info_property);
    }
    info
}

/// An argument by name, or by position.
fn argument(arguments: &PhpArray, name: &str, position: i64) -> Value {
    arguments
        .get(&Key::from(name))
        .or_else(|| arguments.get(&Key::Int(position)))
        .cloned()
        .unwrap_or_default()
}

/// `new TestPaginationController()`.
#[derive(Debug)]
struct TestPaginationController;

impl PhpObject for TestPaginationController {
    fn class(&self) -> &str {
        TEST_PAGINATION_CONTROLLER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }
}

/// `new NamedPaginatorConsumer($blogPaginator, $targetedPaginator,
/// $explicitPaginator)`: its public readonly properties.
#[derive(Debug)]
struct NamedPaginatorConsumer(PhpArray);

impl PhpObject for NamedPaginatorConsumer {
    fn class(&self) -> &str {
        NAMED_PAGINATOR_CONSUMER
    }

    fn properties(&self) -> PhpArray {
        self.0.clone()
    }
}

/// A live fixture component (`LivePaginationComponent` or
/// `LiveAutoRoutePaginationComponent`): the trait's properties in the
/// property store (the live props the hydration writes), the paginator
/// and the request stack.
struct LiveFixture {
    info: ClassInfo,
    store: PropertyStore,
    paginator: Value,
    request_stack: Mutex<Option<RequestStack>>,
    /// `->path('/products')` in `createPagination()`.
    path: Option<&'static str>,
}

impl fmt::Debug for LiveFixture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveFixture")
            .field("class", &self.info.name)
            .finish_non_exhaustive()
    }
}

/// The component while one of its methods runs: the trait's state, read
/// from and written back to the object's properties.
struct Component {
    state: PaginationState,
    paginator: Arc<Paginator>,
    path: Option<&'static str>,
}

impl ComponentWithPaginationTrait for Component {
    fn pagination_state(&self) -> &PaginationState {
        &self.state
    }

    fn pagination_state_mut(&mut self) -> &mut PaginationState {
        &mut self.state
    }

    /// `$this->paginator->query(range(1, 30))->perPage(10)`, then
    /// `->path('/products')` for `LivePaginationComponent`.
    fn create_pagination(&mut self) -> Result<PaginationBuilder> {
        let builder = self
            .paginator
            .query(Value::Array(PhpArray::list((1..=30).map(Value::Int))))?
            .per_page(10)?;
        Ok(match self.path {
            Some(path) => builder.path(path),
            None => builder,
        })
    }
}

impl LiveFixture {
    /// Runs `f` on the component, then writes its live props back.
    fn with<T>(&self, f: impl FnOnce(&mut Component) -> Result<T>) -> Result<T> {
        let paginator = PaginatorObject::of(&self.paginator).ok_or_else(|| {
            Thrown::new("TypeError", "The paginator is not a PaginatorInterface.", 0)
        })??;
        let mut state = PaginationState::default();
        state.page = to_int(&self.store.get("page").unwrap_or(Value::Int(1)));
        state.pagination_route = match self.store.get("paginationRoute") {
            Some(Value::String(route)) => Some(route.to_string_lossy().into_owned()),
            _ => None,
        };
        state.pagination_route_params = match self.store.get("paginationRouteParams") {
            Some(Value::Array(params)) => params,
            _ => PhpArray::new(),
        };
        let mut component = Component {
            state,
            paginator,
            path: self.path,
        };
        let request_stack = self
            .request_stack
            .lock()
            .expect("the request stack is not poisoned")
            .clone();
        if let Some(request_stack) = request_stack {
            component.set_pagination_request_stack(request_stack);
        }
        let result = f(&mut component);
        let state = component.state;
        self.store.set("page", Value::Int(state.page));
        self.store.set(
            "paginationRoute",
            state
                .pagination_route
                .map_or(Value::Null, |route| Value::from(route.as_str())),
        );
        self.store.set(
            "paginationRouteParams",
            Value::Array(state.pagination_route_params),
        );
        result
    }

    fn call(&self, name: &str, arguments: &[Value]) -> Result<Value> {
        let first = || arguments.first().cloned().unwrap_or_default();
        match name.to_ascii_lowercase().as_str() {
            "setpaginationrequeststack" => {
                *self
                    .request_stack
                    .lock()
                    .expect("the request stack is not poisoned") =
                    RequestStackObject::stack(&first());
                Ok(Value::Null)
            }
            "capturepaginationroute" => self.with(|component| {
                component.capture_pagination_route();
                Ok(Value::Null)
            }),
            "modifypageprop" => {
                let live_prop = first()
                    .as_object()
                    .and_then(|object| object.downcast_ref::<LiveProp>().cloned())
                    .unwrap_or_default();
                self.with(|component| {
                    let live_prop = component.modify_page_prop(&live_prop)?;
                    Ok(Value::Object(new_object(live_prop)))
                })
            }
            "getpagination" => {
                self.with(|component| Ok(Value::Object(component.get_pagination()?)))
            }
            "gotopage" => self.with(|component| {
                component.go_to_page(to_int(&first()))?;
                Ok(Value::Null)
            }),
            "nextpage" => self.with(|component| {
                component.next_page()?;
                Ok(Value::Null)
            }),
            "previouspage" => self.with(|component| {
                component.previous_page()?;
                Ok(Value::Null)
            }),
            "resetpage" => self.with(|component| {
                component.reset_page();
                Ok(Value::Null)
            }),
            "getpaginationlinkattributes" => Ok(Closure::object(|arguments| {
                let link = match arguments.first() {
                    Some(Value::Array(link)) => link.clone(),
                    _ => PhpArray::new(),
                };
                Value::Array(pagination_link_attributes(&link))
            })),
            // `DefaultActionTrait::__invoke()`
            _ => Ok(Value::Null),
        }
    }
}

impl PhpObject for LiveFixture {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn methods(&self) -> Vec<String> {
        self.info.methods.iter().map(|m| m.name.clone()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<StdResult<Value, Thrown>> {
        self.methods()
            .iter()
            .any(|method| method.eq_ignore_ascii_case(name))
            .then(|| self.call(name, arguments).map_err(Into::into))
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// The live fixture components: class, and the path their
/// `createPagination()` sets.
const LIVE_COMPONENTS: [(&str, Option<&str>); 2] = [
    (LIVE_PAGINATION_COMPONENT, Some("/products")),
    (LIVE_AUTO_ROUTE_PAGINATION_COMPONENT, None),
];

/// The class `class` of `registry`, to give a constructor.
fn metadata(registry: &ClassRegistry, class: &str) -> ClassMetadata {
    registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
}

/// Declares the fixture services to `registry` (their constructors), and
/// the live components to twig-component, live-component and type-info's
/// class table.
pub fn register(registry: &mut ClassRegistry) {
    let controller = metadata(registry, TEST_PAGINATION_CONTROLLER)
        .with_constructor(|_| Ok(Value::Object(new_object(TestPaginationController))));
    let consumer = metadata(registry, NAMED_PAGINATOR_CONSUMER).with_constructor(|arguments| {
        let mut properties = PhpArray::new();
        for (position, name) in ["blogPaginator", "targetedPaginator", "explicitPaginator"]
            .into_iter()
            .enumerate()
        {
            let position = i64::try_from(position).unwrap_or_default();
            properties.insert(name, argument(arguments, name, position));
        }
        Ok(Value::Object(new_object(NamedPaginatorConsumer(
            properties,
        ))))
    });
    registry.add_class(controller);
    registry.add_class(consumer);

    for (class, path) in LIVE_COMPONENTS {
        let info = class_info(class);
        class_table::declare_class(info.clone());
        let mut page_arguments = PhpArray::new();
        page_arguments.insert("writable", Value::Bool(true));
        page_arguments.insert("url", Value::Bool(true));
        page_arguments.insert("modifier", Value::from("modifyPageProp"));
        register_live_component_class(
            with_trait_attributes(LiveComponentClass::new(info.clone()).with_as_live_component())
                .live_prop_arguments("page", page_arguments)
                .live_prop_arguments("paginationRoute", PhpArray::new())
                .live_prop_arguments("paginationRouteParams", PhpArray::new()),
        );
        register_component_class(
            ComponentClass::new(info.clone()).post_mount(POST_MOUNT, PostMount { priority: 0 }),
        );
        let metadata = metadata(registry, class).with_constructor(move |arguments| {
            Ok(Value::Object(new_object(LiveFixture {
                store: PropertyStore::new(&info),
                info: info.clone(),
                paginator: argument(arguments, "paginator", 0),
                request_stack: Mutex::new(None),
                path,
            })))
        });
        registry.add_class(metadata);
    }
}

/// A PHP exception as a controller's throwable.
fn throwable(thrown: Thrown) -> Throwable {
    Arc::new(thrown)
}

/// `$object->$method(...$arguments)` of a controller.
fn call(object: &Value, method: &str, arguments: &[Value]) -> StdResult<Value, Throwable> {
    let Value::Object(target) = object else {
        return Err(throwable(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
            0,
        )));
    };
    target
        .call_method(method, arguments)
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::{method}()", target.class()),
                0,
            ))
        })
        .map_err(throwable)
}

/// A method of `class` that runs on the controller object.
fn method(
    class: &'static str,
    name: &'static str,
    parameters: Vec<Parameter>,
    body: impl Fn(&Value, &[Value]) -> StdResult<ControllerResult, Throwable> + Send + Sync + 'static,
) -> Method {
    let unbound = Controller::new(move |_| {
        Err(throwable(Thrown::new(
            "Error",
            format!("Non-static method {class}::{name}() cannot be called statically"),
            0,
        )))
    })
    .with_name(format!("{class}::{name}"))
    .with_parameters(parameters);
    Method::new(name, unbound).with_this(body)
}

/// `TestPaginationController::__invoke(PaginatorInterface $paginator):
/// Response`: `new Response($paginator::class)`.
fn controller_class() -> Class {
    Class::new(TEST_PAGINATION_CONTROLLER).with_method(method(
        TEST_PAGINATION_CONTROLLER,
        "__invoke",
        vec![Parameter::new("paginator").typed("Symfony\\UX\\Pagination\\PaginatorInterface")],
        |_, arguments| {
            let class = match arguments.first() {
                Some(Value::Object(paginator)) => paginator.class().to_owned(),
                _ => String::new(),
            };
            let response = Response::new(
                Some(PhpString::from(class)),
                200,
                ResponseHeaderBag::empty(),
            )
            .map_err(|e| Arc::new(e) as Throwable)?;
            Ok(ControllerResult::Response(Handle::new(response)))
        },
    ))
}

/// A live fixture component's public methods (its actions are
/// controllers), each running on the component object.
fn component_class(class: &'static str) -> Class {
    recorded(class)["methods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|method| method["visibility"].as_str() == Some("public"))
        .fold(Class::new(class), |declared, json| {
            let name: &'static str = json["name"].as_str().expect("method name");
            let parameters = json["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|parameter| {
                    let mut declared = Parameter::new(parameter["name"].as_str().expect("name"));
                    if let Some(ty) = parameter["type"].as_str() {
                        declared = declared.typed(ty);
                    }
                    declared
                })
                .collect();
            declared.with_method(method(
                class,
                name,
                parameters,
                move |component, arguments| {
                    // `int $page`, outside strict mode
                    let arguments: Vec<Value> = arguments
                        .iter()
                        .map(|argument| match argument {
                            Value::String(_) => Value::Int(to_int(argument)),
                            other => other.clone(),
                        })
                        .collect();
                    Ok(ControllerResult::Value(call(component, name, &arguments)?))
                },
            ))
        })
}

/// Declares the program of this thread: the controller classes of the
/// request handling.
pub fn declare() {
    let mut classes = Program::new();
    classes
        .declare_class(controller_class())
        .expect("controller class");
    for (class, _) in LIVE_COMPONENTS {
        classes
            .declare_class(component_class(class))
            .expect("component class");
    }
    classes
        .declare_class(batch_action_controller::declare_class())
        .expect("batch action controller class");
    program::declare(program::Program::new(classes, Registry::default()));
}
