//! The services that an application uses by their interfaces, and a
//! template finder of an application's own class, as PHP gave them
//! (`scripts/record.sh twig-component-objects`).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "container services share their objects"
)]

use std::sync::Arc;

use php_value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value, php_array};
use rstest::{fixture, rstest};
use serde_json::{Value as Json, json};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::EventDispatcherObject;
use symfony_property_access::PropertyAccess;
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_twig_bridge::service::{ArrayLoaderObject, EnvironmentObject, ExtensionObject};
use symfony_ux_twig_component::dependency_injection::service_objects::{
    COMPONENT_EXTENSION, COMPONENT_FACTORY, COMPONENT_PROPERTIES, COMPONENT_RENDERER,
    COMPONENT_RENDERER_INTERFACE, COMPONENT_STACK, COMPONENT_TEMPLATE_FINDER,
    COMPONENT_TEMPLATE_FINDER_INTERFACE, register_classes,
};

use crate::kernel::generated;

const RECORDED: &str = include_str!("data/objects.json");

/// The recorder's `ShopFinder`, with the finder that it decorates.
#[derive(Debug)]
struct ShopFinder(Object);

impl PhpObject for ShopFinder {
    fn class(&self) -> &'static str {
        "ShopFinder"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == COMPONENT_TEMPLATE_FINDER_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let component = arguments[0].to_php_string()?.to_string_lossy().into_owned();
        if component == "shop:closed" {
            return Some(Err(Thrown::new(
                "DomainException",
                "The shop is closed.",
                7,
            )));
        }
        let component = Value::from(component.replace("shop:", "").as_str());
        self.0.call_method(name, &[component])
    }
}

/// The services of the recorder.
struct Services {
    finder: Object,
    renderer: Object,
}

#[fixture]
fn services() -> Services {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let new = |class: &str, arguments: PhpArray| {
        let class = registry.class(class).unwrap();
        class
            .constructor
            .as_ref()
            .unwrap()
            .call(&arguments)
            .unwrap()
    };
    let loader = ArrayLoaderObject::value(generated::fixtures::TEMPLATES);
    let twig = EnvironmentObject::new(loader.clone(), php_array!["strict_variables" => true]);
    let extension = new(COMPONENT_EXTENSION, PhpArray::new());
    twig.add_extension(ExtensionObject::of(&extension).unwrap())
        .unwrap();
    let twig = Value::Object(twig);
    let finder = new(COMPONENT_TEMPLATE_FINDER, php_array![loader, "components"]);
    let finder = finder.as_object().unwrap().clone();
    let accessor = Arc::new(PropertyAccess::create_property_accessor());
    let accessor = Value::new_object(PropertyAccessorObject(accessor));
    let dispatcher = EventDispatcherObject::event_dispatcher().into_value();
    let arguments = php_array![
        Value::new_object(ShopFinder(finder.clone())),
        Value::new_object(ServiceLocator::new(Vec::new())),
        accessor.clone(),
        dispatcher.clone(),
        PhpArray::new(),
        PhpArray::new(),
        twig.clone(),
    ];
    let factory = new(COMPONENT_FACTORY, arguments);
    let properties = new(COMPONENT_PROPERTIES, php_array![accessor]);
    let stack = new(COMPONENT_STACK, PhpArray::new());
    let arguments = php_array![twig, dispatcher, factory, properties, stack];
    let renderer = new(COMPONENT_RENDERER, arguments);
    Services {
        finder,
        renderer: renderer.as_object().unwrap().clone(),
    }
}

/// What the recorder wrote for the case `name`.
fn recorded(name: &str) -> Json {
    let cases: Json = serde_json::from_str(RECORDED).unwrap();
    cases[name].clone()
}

/// What the recorder writes for a call.
fn outcome(object: &Object, method: &str, arguments: &[Value]) -> Json {
    let text = |text: &PhpString| text.to_string_lossy().into_owned();
    match object.call_method(method, arguments).unwrap() {
        Ok(given) => {
            json!({"gives": given.to_php_string().filter(|_| !given.is_null()).map(|given| text(&given))})
        }
        Err(thrown) => json!({
            "class": thrown.class,
            "message": text(&thrown.message),
            "code": thrown.code,
        }),
    }
}

#[rstest]
#[case::found("found", "CommaProps")]
#[case::not_found("not_found", "shop:CommaProps")]
fn the_finder_finds_by_name(services: Services, #[case] name: &str, #[case] component: &str) {
    let found = outcome(
        &services.finder,
        "findAnonymousComponentTemplate",
        &[component.into()],
    );
    assert_eq!(found, recorded(name));
}

#[rstest]
#[case::rendered(
    "rendered",
    vec!["shop:CommaProps".into(), php_array!["bar" => "<b>"].into()]
)]
#[case::no_props("no_props", vec!["shop:BasicComponent".into()])]
#[case::unknown("unknown", vec!["shop:Missing".into(), PhpArray::new().into()])]
#[case::closed("closed", vec!["shop:closed".into(), PhpArray::new().into()])]
fn the_renderer_uses_the_finder_of_the_application(
    services: Services,
    #[case] name: &str,
    #[case] arguments: Vec<Value>,
) {
    let output = outcome(&services.renderer, "createAndRender", &arguments);
    assert_eq!(output, recorded(name));
}

#[rstest]
fn the_finder_has_its_interface(services: Services) {
    let is_finder = services
        .finder
        .instance_of(COMPONENT_TEMPLATE_FINDER_INTERFACE);
    assert_eq!(json!({"gives": is_finder}), recorded("finder_interface"));
}

#[rstest]
fn the_renderer_has_its_interface(services: Services) {
    let is_renderer = services.renderer.instance_of(COMPONENT_RENDERER_INTERFACE);
    assert_eq!(
        json!({"gives": is_renderer}),
        recorded("renderer_interface")
    );
}
