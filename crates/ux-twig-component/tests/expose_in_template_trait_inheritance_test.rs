//! tests/Integration/ExposeInTemplateTraitInheritanceTest.php: names and
//! assertions are PHPUnit's, on the test kernel.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/ExposeInTemplateTraitInheritanceTest.php

use php_value::{PhpArray, Value};

use crate::kernel::render_with;

/// `renderComponent($name)`.
fn render_component(name: &str) -> String {
    let mut context = PhpArray::new();
    context.insert("name", Value::from(name));
    context.insert("data", Value::Array(PhpArray::new()));
    render_with("render_component.html.twig", context).unwrap()
}

/// Sanity check: the parent component itself must expose the trait property.
/// This works in all versions because the parent directly uses the trait.
#[test]
fn testParentComponentExposesTraitProperty() {
    let output = render_component("WithExposedTraitParent");

    assert!(output.contains("ExposedFromTrait: trait-value"));
}

/// Regression test for Bug #1: the child component must also expose the
/// private trait property inherited through the parent class.
#[test]
fn testChildComponentExposesInheritedTraitProperty() {
    let output = render_component("WithExposedTraitChild");

    assert!(
        output.contains("ExposedFromTrait: trait-value"),
        "A child component must expose private #[ExposeInTemplate] properties from traits used by its parent class."
    );
}
