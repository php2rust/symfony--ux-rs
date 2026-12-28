//! Port of tests/Integration/LivePropInheritanceTest.php: the metadata
//! factory is built as the container builds
//! `ux.live_component.metadata_factory`. The fixtures
//! `LivePropInheritanceParent` (with `HasLivePropTrait`) and
//! `LivePropInheritanceChild` are class metadata.
//!
//! Upstream: symfony/ux-live-component tests/Integration/LivePropInheritanceTest.php

use php_value::reflection::{ClassInfo, MethodInfo};
use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::attribute::as_live_component::AsLiveComponent;
use symfony_ux_live_component::attribute::live_listener::LiveListener;
use symfony_ux_live_component::attribute::live_prop::{LivePropArgs, Writable};
use symfony_ux_live_component::attribute::{LiveComponentClass, MethodAttribute};
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory,
};
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

use crate::live_fixtures::{FixtureClass, live_prop, typed};

const NS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\";

/// The component factory, which `createPropMetadatas()` does not ask.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("createPropMetadatas() does not ask the component factory")
    }
}

/// tests/Fixtures/Component/LivePropInheritanceParent.php (with
/// `DefaultActionTrait` and `HasLivePropTrait`).
fn parent_class() -> LiveComponentClass {
    let name = format!("{NS}LivePropInheritanceParent");
    let mut info = ClassInfo::new(&name);
    // HasLivePropTrait: #[LiveProp(writable: true, fieldName: 'getFormName()')]
    info.properties.push(typed(
        &name,
        "formValues",
        "array",
        Value::Array(php_array![]),
    ));
    info.methods
        .push(MethodInfo::new("__invoke").returns("void"));
    info.methods
        .push(MethodInfo::new("getFormName").returns("string"));
    info.methods.push(MethodInfo::new("save").returns("void"));
    LiveComponentClass::new(info)
        .live_prop(
            "formValues",
            live_prop(LivePropArgs {
                writable: Writable::Bool(true),
                field_name: Some("getFormName()".to_owned()),
                ..LivePropArgs::default()
            }),
        )
        .with("save", MethodAttribute::LiveAction)
        .with(
            "save",
            MethodAttribute::LiveListener(LiveListener::new("save")),
        )
}

/// tests/Fixtures/Component/LivePropInheritanceChild.php.
fn child_class() -> LiveComponentClass {
    LiveComponentClass::new(ClassInfo::new(&format!("{NS}LivePropInheritanceChild")))
        .extends(&parent_class())
}

/// The fixtures, declared, as objects of which `getFormName()` returns
/// `'live_prop_inheritance_form'`.
struct Fixtures {
    parent: FixtureClass,
    child: FixtureClass,
}

#[fixture]
fn fixtures() -> Fixtures {
    let form_name = || Value::from("live_prop_inheritance_form");
    Fixtures {
        parent: FixtureClass::declare(parent_class()).returning("getFormName", form_name()),
        child: FixtureClass::declare(child_class()).returning("getFormName", form_name()),
    }
}

/// `findPropMetadata($componentClass, $propName)`.
fn find_prop_metadata(class: &FixtureClass, prop_name: &str) -> Option<LivePropMetadata> {
    let factory = LiveComponentMetadataFactory::new(
        Box::new(NoComponents),
        Box::new(ReflectionExtractor::default()),
        TypeResolver::create(None),
        None,
        PhpArray::new(),
    );
    factory
        .create_prop_metadatas(&class.info)
        .unwrap()
        .into_iter()
        .find(|prop| prop.get_name() == prop_name)
}

#[rstest]
fn testParentComponentHasLivePropWithFieldName(fixtures: Fixtures) {
    let prop = find_prop_metadata(&fixtures.parent, "formValues")
        .expect("formValues LiveProp must be registered on the parent component.");

    let component = fixtures.parent.create();
    assert_eq!(
        "live_prop_inheritance_form",
        prop.calculate_field_name(&*component, "formValues")
            .unwrap()
    );
}

#[rstest]
fn testChildComponentInheritsLivePropWithFieldName(fixtures: Fixtures) {
    let prop = find_prop_metadata(&fixtures.child, "formValues")
        .expect("formValues LiveProp must be registered on the child component.");

    let component = fixtures.child.create();
    assert_eq!(
        "live_prop_inheritance_form",
        prop.calculate_field_name(&*component, "formValues")
            .unwrap()
    );
}

#[rstest]
fn testParentComponentHasSaveAction() {
    assert!(AsLiveComponent::is_action_allowed(&parent_class(), "save"));
}

#[rstest]
fn testChildComponentInheritsLiveAction() {
    assert!(AsLiveComponent::is_action_allowed(&child_class(), "save"));
}

#[rstest]
fn testChildComponentInheritsLiveListener() {
    let listeners = AsLiveComponent::live_listeners(&child_class());

    assert!(listeners.contains(&php_array!["action" => "save", "event" => "save"]));
}
