//! Tests of `LiveComponentStack` (upstream has none): the current live
//! component is the nearest one whose class has `#[AsLiveComponent]`.
//!
//! Upstream: none

use php_value::object::StdClass;
use php_value::reflection::ClassInfo;
use php_value::value::new_object;
use php_value::{Object, PhpArray};
use rstest::rstest;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::util::live_component_stack::LiveComponentStack;
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_stack::ComponentStack;
use symfony_ux_twig_component::mounted_component::{
    ComponentAttributesHandle, MountedComponent, MountedComponentHandle,
};
use twig::runtime::escaper::EscaperRuntime;

use crate::live_fixtures::FixtureClass;

fn mounted(name: &str, component: Object) -> MountedComponentHandle {
    MountedComponentHandle::new(MountedComponent::new(
        name,
        component,
        ComponentAttributesHandle::new(ComponentAttributes::new(
            PhpArray::new(),
            EscaperRuntime::new(b"UTF-8"),
        )),
        Some(PhpArray::new()),
        PhpArray::new(),
    ))
}

fn live(class: &str) -> Object {
    FixtureClass::declare(LiveComponentClass::new(ClassInfo::new(class)).with_as_live_component())
        .create()
}

fn plain(class: &str) -> Object {
    FixtureClass::declare(LiveComponentClass::new(ClassInfo::new(class))).create()
}

fn name_of(component: &MountedComponentHandle) -> String {
    String::from_utf8_lossy(component.name()).into_owned()
}

#[rstest]
#[case::empty(&[], None)]
#[case::not_live(&["twig"], None)]
#[case::current_live(&["outer_live", "inner_live"], Some("inner_live"))]
#[case::live_parent(&["outer_live", "twig"], Some("outer_live"))]
#[case::std_class(&["std"], None)]
fn current_live_component(#[case] names: &[&str], #[case] expected: Option<&str>) {
    let stack = ComponentStack::new();
    for name in names {
        let component = match *name {
            "outer_live" => live("StackOuterLive"),
            "inner_live" => live("StackInnerLive"),
            "twig" => plain("StackPlainComponent"),
            _ => new_object(StdClass::default()),
        };
        stack.push(mounted(name, component)).unwrap();
    }
    let live_stack = LiveComponentStack::new(&stack);

    assert_eq!(
        live_stack
            .current_live_component()
            .unwrap()
            .as_ref()
            .map(name_of)
            .as_deref(),
        expected
    );
}

#[rstest]
fn delegates_to_the_component_stack() {
    let stack = ComponentStack::new();
    stack
        .push(mounted("parent", plain("StackPlainComponent")))
        .unwrap();
    stack
        .push(mounted("child", plain("StackPlainComponent")))
        .unwrap();
    let live_stack = LiveComponentStack::new(&stack);

    assert_eq!(
        (
            live_stack
                .current_component()
                .unwrap()
                .as_ref()
                .map(name_of),
            live_stack.parent_component().unwrap().as_ref().map(name_of),
            live_stack.has_parent_component().unwrap(),
        ),
        (Some("child".to_owned()), Some("parent".to_owned()), true)
    );
}
