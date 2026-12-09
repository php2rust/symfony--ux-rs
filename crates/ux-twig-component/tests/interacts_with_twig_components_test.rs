//! tests/Integration/Test/InteractsWithTwigComponentsTest.php: names,
//! data providers and assertions are PHPUnit's, on the test kernel.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/Test/InteractsWithTwigComponentsTest.php

use php_value::value::new_object;
use php_value::{PhpArray, PhpObject, Value};
use rstest::rstest;
use symfony_ux_twig_component::test::interacts_with_twig_components::InteractsWithTwigComponents;
use symfony_ux_twig_component::test::rendered_component::RenderedComponent;

use crate::kernel::Kernel;

/// `ComponentA::class`.
const COMPONENT_A: &str = "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Component\\ComponentA";

/// `ServiceA::class`.
const SERVICE_A: &str = "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Service\\ServiceA";

/// `WithSlots::class`.
const WITH_SLOTS: &str = "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Component\\WithSlots";

/// `$object instanceof $class` (php-value's `instance_of()` leaves out
/// the object's own class).
fn is_instance_of(object: &dyn PhpObject, class: &str) -> bool {
    object.class().eq_ignore_ascii_case(class) || object.instance_of(class)
}

/// `['propA' => 'prop a value', 'propB' => 'prop b value']`.
fn props() -> PhpArray {
    let mut data = PhpArray::new();
    data.insert("propA", Value::from("prop a value"));
    data.insert("propB", Value::from("prop b value"));
    data
}

#[rstest]
#[case::component_a("component_a")]
#[case::component_a_class(COMPONENT_A)]
fn testCanMountComponent(#[case] name: &str) {
    let component = Kernel::boot().mount_twig_component(name, props()).unwrap();

    assert!(is_instance_of(&*component, COMPONENT_A));
    let service = component.call_method("getService", &[]).unwrap().unwrap();
    assert!(matches!(&service, Value::Object(o) if is_instance_of(&**o, SERVICE_A)));
    assert_eq!(
        component.property(b"propA"),
        Some(Value::from("prop a value"))
    );
    assert_eq!(
        component.call_method("getPropB", &[]).unwrap().unwrap(),
        Value::from("prop b value")
    );
}

#[rstest]
#[case::component_a("component_a")]
#[case::component_a_class(COMPONENT_A)]
fn testCanRenderComponent(#[case] name: &str) {
    let rendered = Kernel::boot()
        .render_twig_component(name, props(), None, PhpArray::new())
        .unwrap();

    assert!(rendered.to_string().contains("propA: prop a value"));
    assert!(rendered.to_string().contains("propB: prop b value"));
    assert!(rendered.to_string().contains("service: service a value"));
    assert_eq!(
        2,
        rendered.crawler().unwrap().filter("ul li").unwrap().count()
    );
}

#[rstest]
#[case::with_slots("WithSlots")]
#[case::with_slots_class(WITH_SLOTS)]
fn testCanRenderComponentWithSlots(#[case] name: &str) {
    let kernel = Kernel::boot();
    let slot2: RenderedComponent = kernel
        .render_twig_component("component_a", props(), None, PhpArray::new())
        .unwrap();
    let mut blocks = PhpArray::new();
    blocks.insert("slot1", Value::from("<p>some slot1 content</p>"));
    blocks.insert("slot2", Value::Object(new_object(slot2)));
    let rendered = kernel
        .render_twig_component(name, PhpArray::new(), Some("<p>some content</p>"), blocks)
        .unwrap()
        .to_string();

    assert!(rendered.contains("<p>some content</p>"));
    assert!(rendered.contains("<p>some slot1 content</p>"));
    assert!(rendered.contains("propA: prop a value"));
    assert!(rendered.contains("propB: prop b value"));
    assert!(rendered.contains("service: service a value"));
}
