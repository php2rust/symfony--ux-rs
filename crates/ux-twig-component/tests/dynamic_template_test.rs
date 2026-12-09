//! tests/Integration/DynamicTemplateTest.php: names and assertions are
//! PHPUnit's, through `InteractsWithTwigComponents` on the test kernel.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/DynamicTemplateTest.php

use php_value::{PhpArray, Value};
use symfony_ux_twig_component::test::interacts_with_twig_components::InteractsWithTwigComponents;

use crate::kernel::Kernel;

/// `$this->renderTwigComponent($name, $data)`, as a string.
fn render_twig_component(name: &str, data: PhpArray) -> Result<String, twig::Error> {
    Kernel::boot()
        .render_twig_component(name, data, None, PhpArray::new())
        .map(|rendered| rendered.to_string())
}

/// `['type' => $type]`.
fn type_prop(value: &str) -> PhpArray {
    let mut data = PhpArray::new();
    data.insert("type", Value::from(value));
    data
}

#[test]
fn testTemplateResolvedAutomaticallyWhenNotProvided() {
    // When no template is explicitly configured, the default resolution mechanism should be applied.
    let rendered = render_twig_component("default_template_component", PhpArray::new()).unwrap();

    assert!(rendered.contains("Default Template Works!"));
}

#[test]
fn testTemplateResolvedFromString() {
    // Ensures that a template defined as a string is properly resolved.
    let rendered = render_twig_component("string_template_component", PhpArray::new()).unwrap();

    assert!(rendered.contains("String Template Works!"));
}

#[test]
fn testTemplateChangesBasedOnComponentProps() {
    // 1. Default Type props
    let html = render_twig_component("method_template_component", type_prop("default")).unwrap();
    assert!(html.contains("Default"));

    // 2. Custom Type props
    let html = render_twig_component("method_template_component", type_prop("custom")).unwrap();
    assert!(html.contains("Custom"));
}

#[test]
fn testTemplateFromMethodThrowsExceptionWhenMethodIsMissing() {
    // Using FromMethod with a non-existing or non-callable method must throw a LogicException.
    let error = render_twig_component("missing_method_component", PhpArray::new()).unwrap_err();

    assert_eq!(error.class(), "Twig\\Error\\RuntimeError");
    assert!(String::from_utf8_lossy(error.message()).contains("does not exist or is not callable"));
}
