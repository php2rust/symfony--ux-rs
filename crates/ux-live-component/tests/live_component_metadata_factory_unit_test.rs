//! Port of tests/Unit/Metadata/LiveComponentMetadataFactoryTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Metadata/LiveComponentMetadataFactoryTest.php

use php_value::{Object, PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory,
};
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

use crate::kernel_components;

const COMPONENT2: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\Component2";

/// `new \ReflectionClass(ComponentFactory::class)->newInstanceWithoutConstructor()`.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("the hook methods do not ask the component factory")
    }
}

/// `createFactory($hookMethods)`.
fn create_factory(hook_methods: PhpArray) -> LiveComponentMetadataFactory {
    LiveComponentMetadataFactory::new(
        Box::new(NoComponents),
        Box::new(ReflectionExtractor::default()),
        TypeResolver::create(None),
        None,
        hook_methods,
    )
}

/// `new Component2()`.
#[fixture]
fn component() -> Object {
    let mut classes = ClassRegistry::default();
    kernel_components::register(&mut classes);
    let class = classes.class(COMPONENT2).expect("Component2");
    let constructor = class.constructor.as_ref().expect("a constructor");
    match constructor.call(&PhpArray::new()) {
        Ok(Value::Object(component)) => component,
        other => panic!("{other:?}"),
    }
}

fn listener(action: &str, event: &str) -> Value {
    Value::Array(php_array!["action" => action, "event" => event])
}

#[rstest]
fn testReadsTheHookMethodsListedWhenTheContainerWasCompiled(component: Object) {
    let factory = create_factory(php_array![
        COMPONENT2 => php_array![
            "pre_dehydrate" => php_array!["compiledPreDehydrate"],
            "post_hydrate" => php_array!["compiledPostHydrate"],
            "pre_re_render" => php_array!["compiledPreReRender"],
            "actions" => php_array!["compiledAction"],
            "listeners" => php_array![listener("compiledAction", "compiledEvent")],
        ],
    ]);

    assert_eq!(
        ["compiledPreDehydrate"],
        *factory.pre_dehydrate_methods(&component)
    );
    assert_eq!(
        ["compiledPostHydrate"],
        *factory.post_hydrate_methods(&component)
    );
    assert_eq!(
        ["compiledPreReRender"],
        *factory.pre_re_render_methods(&component)
    );
    assert!(factory.is_action_allowed(&component, "compiledAction"));
    assert!(!factory.is_action_allowed(&component, "increase"));
    assert_eq!(
        php_array![listener("compiledAction", "compiledEvent")],
        factory.live_listeners(&component)
    );
}

#[rstest]
fn testFindsTheHookMethodsOfAClassTheContainerDoesNotDescribe(component: Object) {
    let factory = create_factory(PhpArray::new());

    assert_eq!(
        ["preDehydrateMethod"],
        *factory.pre_dehydrate_methods(&component)
    );
    assert_eq!(
        ["postHydrateMethod"],
        *factory.post_hydrate_methods(&component)
    );
    assert_eq!(
        ["preReRenderMethod"],
        *factory.pre_re_render_methods(&component)
    );
    assert!(factory.is_action_allowed(&component, "increase"));
    assert!(!factory.is_action_allowed(&component, "defaultAction"));
    assert_eq!(
        php_array![
            listener("increaseEvent1", "triggerIncrease"),
            listener("increaseEvent2", "triggerIncrease"),
        ],
        factory.live_listeners(&component)
    );
}
