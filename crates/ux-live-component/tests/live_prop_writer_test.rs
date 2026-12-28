//! Port of tests/Unit/Util/LivePropWriterTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Util/LivePropWriterTest.php

use php_value::reflection::{ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility};
use php_value::{Object, Value};
use rstest::{fixture, rstest};
use symfony_property_access::PropertyAccess;
use symfony_property_access::exception::Class;
use symfony_ux_live_component::attribute::{LiveComponentClass, MethodAttribute};
use symfony_ux_live_component::util::live_prop_writer::LivePropWriter;

use crate::live_fixtures::FixtureClass;

const PARENT: &str = "Symfony\\UX\\LiveComponent\\Tests\\Unit\\Util\\LivePropWriterParent";
const CHILD: &str = "Symfony\\UX\\LiveComponent\\Tests\\Unit\\Util\\LivePropWriterChild";

/// `new LivePropWriterChild()`: `getRate()` and `setRate()` are actions,
/// and `$rate` is a private property of the parent.
#[fixture]
fn component() -> Object {
    let mut rate = PropertyInfo::new("rate")
        .visibility(Visibility::Private)
        .typed("int")
        .default_value(Value::Int(3));
    PARENT.clone_into(&mut rate.class);
    let parent = LiveComponentClass::new(ClassInfo::new(PARENT).property(rate));
    let child = LiveComponentClass::new(
        ClassInfo::new(CHILD)
            .method(MethodInfo::new("getRate").returns("int"))
            .method(
                MethodInfo::new("setRate")
                    .returns("void")
                    .parameter(ParameterInfo::new("rate").typed("int")),
            ),
    )
    .with("getRate", MethodAttribute::LiveAction)
    .with("setRate", MethodAttribute::LiveAction)
    .extends(&parent);
    FixtureClass::declare(child).create()
}

#[rstest]
fn testReadPrivatePropertyOfParentWithLiveActionGetter(component: Object) {
    let property_accessor = PropertyAccess::create_property_accessor();

    let error = LivePropWriter::new(&property_accessor)
        .read(&component, "rate")
        .unwrap_err();

    assert!(matches!(error.class, Class::NoSuchProperty));
    assert_eq!(
        format!("Cannot read property \"rate\" of \"{CHILD}\": its accessor is a LiveAction."),
        error.message
    );
}

#[rstest]
fn testWritePrivatePropertyOfParentWithLiveActionSetter(component: Object) {
    let property_accessor = PropertyAccess::create_property_accessor();

    let error = LivePropWriter::new(&property_accessor)
        .write(&component, "rate", Value::Int(5))
        .unwrap_err();

    assert!(matches!(error.class, Class::NoSuchProperty));
    assert_eq!(
        format!("Cannot write property \"rate\" of \"{CHILD}\": its mutator is a LiveAction."),
        error.message
    );
}
