//! The fixture components of the test kernel (`tests/Fixtures/Component`)
//! as reflection reads them: their classes, properties, methods and
//! attributes, from the classes PHP declared when `data/kernel.json` was
//! recorded, and the constructors of their services (`new $class()`: an
//! object with the class's property defaults).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "method bodies are shared by the objects of a class (Arc)"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use php_value::ops::to_int;
use php_value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php_value::vectors::decode;
use php_value::{Handle, Key, Object, PhpArray, PhpString, Thrown, Value, php_array};
use serde_json::Value as Json;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::as_request;
use symfony_security_core::user::user_interface::user_of;
use symfony_type_info::class_table;
use symfony_ux_live_component::attribute::live_arg::LiveArg;
use symfony_ux_live_component::attribute::live_listener::LiveListener;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::attribute::post_hydrate::PostHydrate;
use symfony_ux_live_component::attribute::pre_dehydrate::PreDehydrate;
use symfony_ux_live_component::attribute::pre_re_render::PreReRender;
use symfony_ux_live_component::attribute::{LiveComponentClass, MethodAttribute};
use symfony_ux_live_component::component_tools_trait::ComponentToolsTrait;
use symfony_ux_live_component::dependency_injection::service_objects::live_responder_of;
use symfony_ux_live_component::live_responder::LiveResponder;
use symfony_ux_live_component::live_response::LiveResponse;
use symfony_ux_live_component::metadata::url_mapping::UrlMapping;
use symfony_ux_twig_component::attribute::ComponentClass;
use symfony_ux_twig_component::attribute::expose_in_template::ExposeInTemplate;
use symfony_ux_twig_component::attribute::post_mount::PostMount;
use symfony_ux_twig_component::dependency_injection::service_objects::register_component_class;

use crate::download_components::{self, ResponseValue};
use crate::form_components::{self, FormComponent};
use crate::live_fixtures::{Body, FixtureClass};
use crate::test_kernel::DATA;
use crate::url_bound_props::{self, UrlBoundProps};
use crate::validating_component::{self, ValidatingComponent};

/// The fixture components' namespace.
const NAMESPACE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\";
const ENTITY_NAMESPACE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\";

const AS_LIVE_COMPONENT: &str = "Symfony\\UX\\LiveComponent\\Attribute\\AsLiveComponent";
const LIVE_PROP: &str = "Symfony\\UX\\LiveComponent\\Attribute\\LiveProp";
const LIVE_ACTION: &str = "Symfony\\UX\\LiveComponent\\Attribute\\LiveAction";
const LIVE_LISTENER: &str = "Symfony\\UX\\LiveComponent\\Attribute\\LiveListener";
const LIVE_ARG: &str = "Symfony\\UX\\LiveComponent\\Attribute\\LiveArg";
const POST_HYDRATE: &str = "Symfony\\UX\\LiveComponent\\Attribute\\PostHydrate";
const PRE_DEHYDRATE: &str = "Symfony\\UX\\LiveComponent\\Attribute\\PreDehydrate";
const PRE_RE_RENDER: &str = "Symfony\\UX\\LiveComponent\\Attribute\\PreReRender";
const POST_MOUNT: &str = "Symfony\\UX\\TwigComponent\\Attribute\\PostMount";
const EXPOSE_IN_TEMPLATE: &str = "Symfony\\UX\\TwigComponent\\Attribute\\ExposeInTemplate";

/// The `LiveProp` constructor's parameters, in order.
const LIVE_PROP_PARAMETERS: [&str; 11] = [
    "writable",
    "hydrateWith",
    "dehydrateWith",
    "useSerializerForHydration",
    "serializationContext",
    "fieldName",
    "format",
    "updateFromParent",
    "onUpdated",
    "url",
    "modifier",
];

/// The recorded attributes of a class, method, parameter or property:
/// `(class, arguments)`.
pub fn attributes(json: &Json) -> Vec<(String, PhpArray)> {
    json["attributes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|attribute| {
            let arguments = match decode(&attribute[1]).expect("attribute arguments") {
                Value::Array(arguments) => arguments,
                _ => PhpArray::new(),
            };
            (
                attribute[0].as_str().expect("attribute class").to_owned(),
                arguments,
            )
        })
        .collect()
}

/// An argument by name, or by its position in `parameters`.
pub fn named<'a>(arguments: &'a PhpArray, parameters: &[&str], name: &str) -> Option<&'a Value> {
    arguments.get(&Key::from(name)).or_else(|| {
        let position = parameters.iter().position(|p| *p == name)?;
        arguments.get(&Key::Int(i64::try_from(position).ok()?))
    })
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

fn optional_text(value: Option<&Value>) -> Option<String> {
    value.filter(|v| !v.is_null()).map(text)
}

/// The property `name` of a recorded object (`new UrlMapping(...)`).
fn object_property(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|object| object.properties().get(&Key::from(name)).cloned())
        .unwrap_or_default()
}

/// `new LiveProp(...)` from its recorded arguments.
fn live_prop(arguments: &PhpArray) -> LiveProp {
    let argument = |name: &str| named(arguments, &LIVE_PROP_PARAMETERS, name);
    let writable = match argument("writable") {
        Some(Value::Array(paths)) => Writable::Paths(paths.values().map(text).collect()),
        Some(value) => Writable::Bool(value.is_truthy()),
        None => Writable::Bool(false),
    };
    let url = match argument("url") {
        None | Some(Value::Bool(false) | Value::Null) => None,
        Some(Value::Bool(true)) => Some(UrlMapping::default()),
        Some(mapping) => Some(UrlMapping {
            as_: optional_text(Some(&object_property(mapping, "as"))),
            map_path: object_property(mapping, "mapPath").is_truthy(),
        }),
    };
    LiveProp::new(LivePropArgs {
        writable,
        hydrate_with: optional_text(argument("hydrateWith")),
        dehydrate_with: optional_text(argument("dehydrateWith")),
        use_serializer_for_hydration: argument("useSerializerForHydration")
            .is_some_and(Value::is_truthy),
        serialization_context: match argument("serializationContext") {
            Some(Value::Array(context)) => context.clone(),
            _ => PhpArray::new(),
        },
        field_name: optional_text(argument("fieldName")),
        format: optional_text(argument("format")),
        update_from_parent: argument("updateFromParent").is_some_and(Value::is_truthy),
        on_updated: argument("onUpdated").cloned().unwrap_or_default(),
        url,
        modifier: optional_text(argument("modifier")),
    })
    .expect("a valid #[LiveProp]")
}

/// `$priority` of a hook attribute.
fn priority(arguments: &PhpArray) -> i64 {
    named(arguments, &["priority"], "priority").map_or(0, to_int)
}

/// The visibility of a recorded member.
fn visibility(json: &Json) -> Visibility {
    match json["visibility"].as_str() {
        Some("private") => Visibility::Private,
        Some("protected") => Visibility::Protected,
        _ => Visibility::Public,
    }
}

/// The class, as reflection sees it, without its parent's members.
pub fn class_info(json: &Json) -> ClassInfo {
    let name = json["name"].as_str().expect("class name");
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
            if parameter["optional"].as_bool() == Some(true) && !parameter["default"].is_null() {
                info_parameter = info_parameter
                    .optional(decode(&parameter["default"]).expect("parameter default"));
            }
            info_method = info_method.parameter(info_parameter);
        }
        info = info.method(info_method);
    }
    for property in json["properties"].as_array().into_iter().flatten() {
        if property["static"].as_bool() == Some(true) {
            continue;
        }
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

/// The fixture component `name` as a `LiveComponentClass` and a
/// `ComponentClass`, its parent first.
fn component(name: &str) -> (LiveComponentClass, ComponentClass) {
    let json = recorded(name);
    let mut live = LiveComponentClass::new(class_info(json));
    let mut post_mounts = Vec::new();
    for (class, _) in attributes(json) {
        if class == AS_LIVE_COMPONENT {
            live = live.with_as_live_component();
        }
    }
    for method in json["methods"].as_array().into_iter().flatten() {
        let method_name = method["name"].as_str().expect("method name");
        for (class, arguments) in attributes(method) {
            let attribute = match class.as_str() {
                LIVE_ACTION => MethodAttribute::LiveAction,
                LIVE_LISTENER => MethodAttribute::LiveListener(LiveListener::new(&text(
                    named(&arguments, &["eventName"], "eventName").expect("eventName"),
                ))),
                POST_HYDRATE => {
                    MethodAttribute::PostHydrate(PostHydrate::new(priority(&arguments)))
                }
                PRE_DEHYDRATE => {
                    MethodAttribute::PreDehydrate(PreDehydrate::new(priority(&arguments)))
                }
                PRE_RE_RENDER => {
                    MethodAttribute::PreReRender(PreReRender::new(priority(&arguments)))
                }
                POST_MOUNT => {
                    post_mounts.push((method_name.to_owned(), priority(&arguments)));
                    continue;
                }
                _ => continue,
            };
            live = live.with(method_name, attribute);
        }
        for parameter in method["parameters"].as_array().into_iter().flatten() {
            for (class, arguments) in attributes(parameter) {
                if class == LIVE_ARG {
                    let name = optional_text(named(&arguments, &["name"], "name"));
                    live = live.live_arg(
                        method_name,
                        parameter["name"].as_str().expect("parameter name"),
                        LiveArg::new(name.as_deref()),
                    );
                }
            }
        }
    }
    for property in json["properties"].as_array().into_iter().flatten() {
        for (class, arguments) in attributes(property) {
            if class == LIVE_PROP {
                let name = property["name"].as_str().expect("property name");
                live = live
                    .live_prop(name, live_prop(&arguments))
                    .live_prop_arguments(name, arguments);
            }
        }
    }
    if let Some(parent) = json["parent"].as_str() {
        let (parent, _) = component(parent);
        live = live.extends(&parent);
    }
    let mut twig = ComponentClass::new(live.info.clone());
    for (method, priority) in post_mounts {
        twig = twig.post_mount(&method, PostMount { priority });
    }
    for method in json["methods"].as_array().into_iter().flatten() {
        for (class, arguments) in attributes(method) {
            if class == EXPOSE_IN_TEMPLATE {
                twig = twig.expose_method(
                    method["name"].as_str().expect("method name"),
                    expose_in_template(&arguments),
                );
            }
        }
    }
    for property in json["properties"].as_array().into_iter().flatten() {
        for (class, arguments) in attributes(property) {
            if class == EXPOSE_IN_TEMPLATE {
                twig = twig.expose_property(
                    property["name"].as_str().expect("property name"),
                    expose_in_template(&arguments),
                );
            }
        }
    }
    (live, twig)
}

/// `new ExposeInTemplate(...)` from its recorded arguments.
fn expose_in_template(arguments: &PhpArray) -> ExposeInTemplate {
    const PARAMETERS: [&str; 3] = ["name", "getter", "destruct"];
    let mut attribute = ExposeInTemplate::new();
    attribute.name = optional_text(named(arguments, &PARAMETERS, "name"));
    attribute.getter = optional_text(named(arguments, &PARAMETERS, "getter"));
    attribute.destruct = named(arguments, &PARAMETERS, "destruct").is_some_and(Value::is_truthy);
    attribute
}

/// The recorded class `name`.
pub fn recorded(name: &str) -> &'static Json {
    DATA["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .find(|class| class["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("{name} was not recorded"))
}

/// The fixture components whose methods do more than return a constant:
/// their hand-written objects.
fn with_behaviour(name: &str) -> Option<fn() -> Object> {
    match name {
        url_bound_props::COMPONENT_WITH_URL_BOUND_PROPS => Some(UrlBoundProps::create),
        _ => None,
    }
}

/// `$this->{property} += $amount` (`$amount` is argument `amount_at`, or
/// 1 when there is none).
fn add(property: &'static str, amount_at: Option<usize>) -> Body {
    Arc::new(move |store, arguments| {
        let amount = amount_at.and_then(|at| arguments.get(at)).map_or(1, to_int);
        let count = store.get(property).as_ref().map_or(0, to_int);
        store.set(property, Value::Int(count + amount));
        Ok(Value::Null)
    })
}

/// `$this->{property} = true`.
fn set_true(property: &'static str) -> Body {
    Arc::new(move |store, _| {
        store.set(property, Value::Bool(true));
        Ok(Value::Null)
    })
}

/// `$this->called = true; $this->arg1 = $arg1; ...` (`Component6::inject()`).
fn inject() -> Body {
    Arc::new(|store, arguments| {
        store.set("called", Value::Bool(true));
        for (at, property) in ["arg1", "arg2", "arg3"].into_iter().enumerate() {
            store.set(property, arguments.get(at).cloned().unwrap_or_default());
        }
        Ok(Value::Null)
    })
}

/// `ComponentToolsTrait` on a fixture object: its `$liveResponder`
/// property.
pub struct Tools<'a>(pub &'a PropertyStore);

impl ComponentToolsTrait for Tools<'_> {
    fn live_responder(&self) -> Handle<LiveResponder> {
        live_responder_of(&self.0.get("liveResponder").unwrap_or_default())
            .expect("setLiveResponder() was called")
    }
}

/// `setLiveResponder($liveResponder)` (`#[Required]`): the container
/// calls it on the components that use `ComponentToolsTrait`.
fn set_live_responder() -> Body {
    Arc::new(|store, arguments| {
        store.set(
            "liveResponder",
            arguments.first().cloned().unwrap_or_default(),
        );
        Ok(Value::Null)
    })
}

/// `$this->total = $this->number1 + $this->number2 + $this->number3`.
fn calculate_total() -> Body {
    Arc::new(|store, _| {
        let total: i64 = ["number1", "number2", "number3"]
            .into_iter()
            .map(|name| store.get(name).as_ref().map_or(0, to_int))
            .sum();
        store.set("total", Value::Int(total));
        Ok(Value::Null)
    })
}

/// `ComponentWithEmit`'s actions: an event (or a browser event) through
/// `ComponentToolsTrait`, then the responder's events in a property.
fn emit_bodies() -> Vec<(&'static str, Body)> {
    fn params() -> Value {
        let mut params = PhpArray::new();
        params.insert("%count%", Value::Int(3));
        params.insert("%name%", Value::from("foo"));
        Value::Array(params)
    }
    vec![
        (
            "actionThatEmits",
            Arc::new(|store, _| {
                let tools = Tools(store);
                tools.emit("event1", php_array!["foo" => "bar", "bar" => "foo"], None);
                store.set(
                    "events",
                    Value::Array(
                        tools
                            .live_responder()
                            .with(LiveResponder::get_events_to_emit),
                    ),
                );
                Ok(Value::Null)
            }),
        ),
        (
            "actionThatEmitsWithNonScalarData",
            Arc::new(|store, _| {
                let tools = Tools(store);
                let mut data = php_array!["foo" => "bar"];
                data.insert("params", params());
                tools.emit("event1", data, None);
                store.set(
                    "events",
                    Value::Array(
                        tools
                            .live_responder()
                            .with(LiveResponder::get_events_to_emit),
                    ),
                );
                Ok(Value::Null)
            }),
        ),
        (
            "actionThatDispatchesABrowserEvent",
            Arc::new(|store, _| {
                let tools = Tools(store);
                tools.dispatch_browser_event(
                    "browser-event",
                    php_array!["fooKey" => "barVal", "barKey" => "fooVal"],
                );
                store.set(
                    "dispatchEvents",
                    Value::Array(
                        tools
                            .live_responder()
                            .with(LiveResponder::get_browser_events_to_dispatch),
                    ),
                );
                Ok(Value::Null)
            }),
        ),
        (
            "actionThatDispatchesABrowserEventWithNonScalarData",
            Arc::new(|store, _| {
                let tools = Tools(store);
                let mut payload = php_array!["fooKey" => "barVal"];
                payload.insert("paramsKey", params());
                tools.dispatch_browser_event("browser-event", payload);
                store.set(
                    "dispatchEvents",
                    Value::Array(
                        tools
                            .live_responder()
                            .with(LiveResponder::get_browser_events_to_dispatch),
                    ),
                );
                Ok(Value::Null)
            }),
        ),
    ]
}

/// `return new RedirectResponse($router->generate('homepage'), 302,
/// $headers)`, with the router as the first argument.
fn redirect_home(headers: &'static [(&'static str, &'static str)]) -> Body {
    Arc::new(move |_, arguments| {
        let router = arguments
            .first()
            .and_then(Value::as_object)
            .ok_or_else(|| {
                Thrown::new("Error", "Call to a member function generate() on null", 0)
            })?;
        let url = router
            .call_method("generate", &[Value::from("homepage")])
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::generate()", router.class()),
                    0,
                ))
            })?;
        let url = url.to_php_string().unwrap_or_default();
        let redirect = RedirectResponse::new(url.to_string_lossy().as_ref(), 302, headers.to_vec())
            .map_err(|e| Thrown::new("InvalidArgumentException", e.to_string(), 0))?;
        Ok(Value::new_object(ResponseValue(Handle::new(
            Response::from(redirect),
        ))))
    })
}

/// `WithActions`: `add()` appends its `$what` argument to `$items`,
/// `redirect()` goes home, `exception()` throws.
fn with_actions_bodies() -> Vec<(&'static str, Body)> {
    vec![
        (
            "add",
            Arc::new(|store, arguments| {
                let mut items = match store.get("items") {
                    Some(Value::Array(items)) => items,
                    _ => PhpArray::new(),
                };
                // a list always has its next index free
                let _ = items.push(arguments.first().cloned().unwrap_or(Value::Null));
                store.set("items", Value::Array(items));
                Ok(Value::Null)
            }),
        ),
        ("redirect", redirect_home(&[])),
        ("deny", Arc::new(|_, _| response("Denied.", 403))),
        (
            "exception",
            Arc::new(|_, _| Err(Thrown::new("RuntimeException", "Exception message", 0))),
        ),
    ]
}

/// `new Response($content, $status)`, as a method returns it.
pub fn response(content: &str, status: i64) -> Result<Value, Thrown> {
    let response = Response::new(
        Some(PhpString::from(content)),
        status,
        ResponseHeaderBag::empty(),
    )
    .map_err(|e| Thrown::new("InvalidArgumentException", e.to_string(), 0))?;
    Ok(Value::new_object(ResponseValue(Handle::new(response))))
}

/// `NoRenderComponent::$preReRenderCalls`.
pub static NO_RENDER_PRE_RE_RENDER_CALLS: AtomicI64 = AtomicI64::new(0);

/// `NoRenderComponent`: each action increments `$count`; all but
/// `incrementAndRender()` return a [`LiveResponse`].
fn no_render_bodies() -> Vec<(&'static str, Body)> {
    vec![
        (
            "increment",
            Arc::new(|store, _| {
                add("count", None)(store, &[])?;
                Ok(Value::new_object(LiveResponse::no_render()))
            }),
        ),
        (
            "incrementWithEvents",
            Arc::new(|store, _| {
                add("count", None)(store, &[])?;
                let count = || store.get("count").unwrap_or_default();
                let tools = Tools(store);
                tools.emit("countIncremented", php_array! { "count" => count() }, None);
                tools
                    .dispatch_browser_event("count:incremented", php_array! { "count" => count() });
                Ok(Value::new_object(LiveResponse::no_render()))
            }),
        ),
        ("incrementAndRender", add("count", None)),
        (
            "incrementAndDownload",
            Arc::new(|store, _| {
                add("count", None)(store, &[])?;
                LiveResponse::download_url("/downloads/report.csv").map(Value::new_object)
            }),
        ),
        (
            "beforeReRender",
            Arc::new(|_, _| {
                NO_RENDER_PRE_RE_RENDER_CALLS.fetch_add(1, Ordering::SeqCst);
                Ok(Value::Null)
            }),
        ),
    ]
}

/// `RouteDefaults::capture(Request $request)`: the route and its `_scope`
/// default, from the request's attributes.
fn capture_route() -> Body {
    Arc::new(|store, arguments| {
        let request = arguments
            .first()
            .and_then(as_request)
            .expect("capture() gets the request");
        for (property, attribute) in [("route", "_route"), ("scope", "_scope")] {
            let value = request.with(|r| r.attributes().get(attribute, Value::Null));
            store.set(property, value);
        }
        Ok(Value::Null)
    })
}

/// `WithActionsNamedLikeMutators`: `$this->calledActions[] = __FUNCTION__`
/// in each action; `getScore()` returns 50, `modifyCost()` its prop.
fn named_like_mutators_bodies() -> Vec<(&'static str, Body)> {
    fn called(name: &'static str, result: Value) -> (&'static str, Body) {
        let body = move |store: &PropertyStore, _: &[Value]| {
            let mut called = match store.get("calledActions") {
                Some(Value::Array(called)) => called,
                _ => PhpArray::new(),
            };
            // a list always has its next index free
            let _ = called.push(Value::from(name));
            store.set("calledActions", Value::Array(called));
            Ok(result.clone())
        };
        (name, Arc::new(body))
    }
    [
        "addCategory",
        "removeCategory",
        "setPrice",
        "rate",
        "addTAG",
        "removeTAG",
        "setDISCOUNT",
        "setCost",
    ]
    .into_iter()
    .map(|name| called(name, Value::Null))
    .chain([
        called("getScore", Value::Int(50)),
        (
            "modifyCost",
            Arc::new(|_, arguments| Ok(arguments.first().cloned().unwrap_or_default())),
        ),
    ])
    .collect()
}

/// `sprintf('note %d: ...', $this->noteId)`.
fn note(secret: &'static str) -> Vec<(&'static str, Body)> {
    vec![(
        "getNote",
        Arc::new(move |store, _| {
            let id = store.get("noteId").as_ref().map_or(0, to_int);
            Ok(Value::from(format!("note {id}: {secret}")))
        }),
    )]
}

/// `RemoveComponent::$preReRenderCalls`.
pub static PRE_RE_RENDER_CALLS: AtomicI64 = AtomicI64::new(0);

/// `RemoveComponent`: `dismiss()` and `dismissWithEvents()` return
/// `LiveResponse::remove()`, `keep()` counts, `beforeReRender()` counts
/// the re-renders in the static property.
fn remove_bodies() -> Vec<(&'static str, Body)> {
    fn remove() -> Value {
        Value::new_object(LiveResponse::remove())
    }
    vec![
        (
            "dismiss",
            Arc::new(|store, arguments| {
                add("count", None)(store, arguments)?;
                Ok(remove())
            }),
        ),
        (
            "dismissWithEvents",
            Arc::new(|store, _| {
                let tools = Tools(store);
                tools.emit("componentRemoved", php_array! { "id" => 42 }, None);
                tools.dispatch_browser_event("component:removed", php_array! { "id" => 42 });
                Ok(remove())
            }),
        ),
        ("keep", add("count", None)),
        (
            "beforeReRender",
            Arc::new(|_, _| {
                PRE_RE_RENDER_CALLS.fetch_add(1, Ordering::SeqCst);
                Ok(Value::Null)
            }),
        ),
    ]
}

/// `$this->username = $user->getUserIdentifier()` (`WithSecurity`; the
/// `#[CurrentUser]` argument).
fn set_username() -> Body {
    Arc::new(|store, arguments| {
        let user = arguments
            .first()
            .and_then(user_of)
            .expect("setUsername() gets the current user");
        store.set("username", Value::from(user.get_user_identifier().as_str()));
        Ok(Value::Null)
    })
}

/// The bodies of the fixture components' methods that change the
/// component (the others return a constant).
fn bodies(short_name: &str) -> Vec<(&'static str, Body)> {
    match short_name {
        "Component2" => vec![
            ("increase", add("count", None)),
            ("increaseEvent1", add("count", Some(0))),
            ("increaseEvent2", add("count", Some(0))),
            ("preDehydrateMethod", set_true("preDehydrateCalled")),
            ("postHydrateMethod", set_true("postHydrateCalled")),
            ("preReRenderMethod", set_true("preReRenderCalled")),
            ("redirect", redirect_home(&[("X-Custom-Header", "1")])),
        ],
        "WithActions" => with_actions_bodies(),
        "RemoveComponent" => remove_bodies(),
        "Component3" => vec![("getProp2Name", Arc::new(|_, _| Ok(Value::from("myProp2"))))],
        "DeferredComponent" => vec![(
            "getLongAwaitedData",
            Arc::new(|_, _| Ok(Value::from("Long awaited data"))),
        )],
        "SimpleTwigComponent" => vec![(
            "getFooBar",
            Arc::new(|store, _| {
                let text = |name: &str| {
                    store
                        .get(name)
                        .and_then(|value| value.to_php_string())
                        .unwrap_or_default()
                };
                let mut foo_bar = text("foo").as_bytes().to_vec();
                foo_bar.extend_from_slice(text("bar").as_bytes());
                Ok(Value::String(PhpString::from(foo_bar)))
            }),
        )],
        "AlternateRoute" | "WithAbsoluteUrl" => vec![("increase", add("count", None))],
        "Component6" => vec![("inject", inject())],
        "TrackRenders" => vec![("preReRender", add("reRenders", None))],
        "WithOnUpdated" => vec![
            ("postMount", calculate_total()),
            ("onNumber1Updated", calculate_total()),
        ],
        "ComponentWithEmit" => emit_bodies(),
        "WithSecurity" => vec![
            ("setUsername", set_username()),
            ("goToPage", Arc::new(|_, _| Ok(Value::Null))),
        ],
        "NoRenderComponent" => no_render_bodies(),
        "NoRenderFromDefaultActionComponent" => vec![(
            "__invoke",
            Arc::new(|_, _| Ok(Value::new_object(LiveResponse::no_render()))),
        )],
        "RouteDefaults" => vec![("capture", capture_route())],
        "WithActionsNamedLikeMutators" => named_like_mutators_bodies(),
        "WithAdminOnlyClass" => note("admin-only-class-secret"),
        "WithAdminOnlyDefaultAction" => note("admin-only-default-action-secret"),
        _ => download_components::bodies(short_name),
    }
}

/// The fixture components (`Tests\Fixtures\Component\*` classes).
pub fn component_names() -> Vec<&'static str> {
    DATA["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .filter(|class| class["kind"].as_str() == Some("class"))
        .filter_map(|class| class["name"].as_str())
        .filter(|name| {
            name.strip_prefix(NAMESPACE)
                .is_some_and(|short| !short.contains('\\'))
        })
        .collect()
}

/// The recorded methods of the class `name` and its parents, the class's
/// own first.
pub fn methods(name: &str) -> Vec<&'static Json> {
    let mut methods: Vec<&'static Json> = Vec::new();
    let mut class = Some(recorded(name));
    while let Some(json) = class {
        for method in json["methods"].as_array().into_iter().flatten() {
            if !methods.iter().any(|m| m["name"] == method["name"]) {
                methods.push(method);
            }
        }
        class = json["parent"].as_str().map(recorded);
    }
    methods
}

/// Declares each fixture component to `registry` (its service's
/// constructor), to twig-component and live-component (its class's
/// attributes) and to type-info's class table.
pub fn register(registry: &mut ClassRegistry) {
    declare_entity_classes();
    form_components::register();
    validating_component::register();
    url_bound_props::declare_to_serializer();
    for name in component_names() {
        let (live, twig) = component(name);
        register_component_class(twig);
        let short_name = name.strip_prefix(NAMESPACE).unwrap_or(name);
        let mut bodies = bodies(short_name);
        if methods(name)
            .iter()
            .any(|method| method["name"].as_str() == Some("setLiveResponder"))
        {
            bodies.push(("setLiveResponder", set_live_responder()));
        }
        let fixture = bodies
            .into_iter()
            .fold(FixtureClass::declare(live), |fixture, (method, body)| {
                fixture.with_body(method, body)
            });
        let behaviour = with_behaviour(name);
        let metadata = registry
            .class(name)
            .map_or_else(|| ClassMetadata::class(name), |c| (*c).clone())
            .with_constructor(move |arguments| {
                Ok(Value::Object(
                    FormComponent::create(
                        &fixture.info,
                        &arguments.values().cloned().collect::<Vec<_>>(),
                    )
                    .or_else(|| ValidatingComponent::create(&fixture.info))
                    .unwrap_or_else(|| {
                        behaviour.map_or_else(|| fixture.create(), |create| create())
                    }),
                ))
            });
        registry.add_class(metadata);
    }
}

/// Declares the fixture entities to type-info's class table, so that
/// `class_exists()` (the validator's metadata factory) finds them.
fn declare_entity_classes() {
    let names = DATA["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .filter_map(|class| class["name"].as_str())
        .filter(|name| name.starts_with(ENTITY_NAMESPACE));
    for name in names {
        if class_table::get(name).is_none() {
            class_table::declare_class(class_info(recorded(name)));
        }
    }
}

/// `new $name(...$arguments)` of a fixture form component, or `None` for
/// another class.
pub fn new_form_component(name: &str, arguments: &[Value]) -> Option<Object> {
    FormComponent::create(&class_info(recorded(name)), arguments)
}
