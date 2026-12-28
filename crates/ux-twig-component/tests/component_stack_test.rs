//! tests/Unit/ComponentStackTest.php: names and assertions are PHPUnit's
//! (`assertNull` is `None`, `assertSame` on objects is `MountedComponentHandle::ptr_eq`).
//!
//! Upstream: symfony/ux-twig-component tests/Unit/ComponentStackTest.php

use php_value::value::new_object;
use php_value::{PhpArray, PhpObject};
use rstest::rstest;
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_stack::ComponentStack;
use symfony_ux_twig_component::mounted_component::{
    ComponentAttributesHandle, MountedComponent, MountedComponentHandle,
};
use twig::runtime::escaper::EscaperRuntime;

/// `new \stdClass()`.
#[derive(Debug)]
struct StdClass;

impl PhpObject for StdClass {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new MountedComponent($name, new \stdClass(), new
/// ComponentAttributes([], new EscaperRuntime()))`.
fn mounted(name: &str) -> MountedComponentHandle {
    MountedComponentHandle::new(MountedComponent::new(
        name,
        new_object(StdClass),
        ComponentAttributesHandle::new(ComponentAttributes::new(
            PhpArray::new(),
            EscaperRuntime::new(b"UTF-8"),
        )),
        Some(PhpArray::new()),
        PhpArray::new(),
    ))
}

/// `assertSame($expected, $actual)` on two objects.
fn same(expected: &MountedComponentHandle, actual: Option<MountedComponentHandle>) -> bool {
    actual.is_some_and(|actual| MountedComponentHandle::ptr_eq(expected, &actual))
}

#[rstest]
fn testPushAndPopAndFetchingComponents() {
    let stack = ComponentStack::new();
    let component1 = mounted("component1");
    let component2 = mounted("component2");

    assert!(stack.pop().unwrap().is_none());
    assert!(stack.current_component().unwrap().is_none());
    assert!(stack.parent_component().unwrap().is_none());

    stack.push(component1.clone()).unwrap();
    assert!(same(&component1, stack.current_component().unwrap()));
    assert!(stack.parent_component().unwrap().is_none());

    stack.push(component2.clone()).unwrap();
    assert!(same(&component2, stack.current_component().unwrap()));
    assert!(same(&component1, stack.parent_component().unwrap()));

    let removed_component = stack.pop().unwrap();
    assert!(same(&component2, removed_component));
    assert!(same(&component1, stack.current_component().unwrap()));
    assert!(stack.parent_component().unwrap().is_none());

    let removed_component = stack.pop().unwrap();
    assert!(same(&component1, removed_component));
    assert!(stack.current_component().unwrap().is_none());
    assert!(stack.parent_component().unwrap().is_none());
}

#[rstest]
fn testResetRemovesAllComponents() {
    let stack = ComponentStack::new();
    stack.push(mounted("component1")).unwrap();
    stack.push(mounted("component2")).unwrap();

    stack.reset().unwrap();

    assert!(stack.current_component().unwrap().is_none());
    assert!(stack.pop().unwrap().is_none());
}
