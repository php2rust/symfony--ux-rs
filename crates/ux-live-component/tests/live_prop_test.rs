//! Port of tests/Unit/Attribute/LivePropTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Attribute/LivePropTest.php

use php_value::{PhpArray, PhpObject, Thrown, Value};
use rstest::rstest;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};

/// `new class {}`.
#[derive(Debug)]
struct EmptyComponent;

impl PhpObject for EmptyComponent {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new class { public function fieldName(): string { return 'foo'; } }`.
#[derive(Debug)]
struct FieldNameComponent;

impl PhpObject for FieldNameComponent {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["fieldName".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("fieldName")
            .then(|| Ok(Value::from("foo")))
    }
}

fn live_prop(args: LivePropArgs) -> LiveProp {
    LiveProp::new(args).unwrap()
}

#[rstest]
fn testHydrateWithMethod() {
    let with = |method: &str| {
        live_prop(LivePropArgs {
            hydrate_with: Some(method.to_owned()),
            ..LivePropArgs::default()
        })
    };
    assert_eq!(Some("someMethod"), with("someMethod").hydrate_method());
    assert_eq!(Some("someMethod"), with("someMethod()").hydrate_method());
}

#[rstest]
fn testDehydrateWithMethod() {
    let with = |method: &str| {
        live_prop(LivePropArgs {
            dehydrate_with: Some(method.to_owned()),
            ..LivePropArgs::default()
        })
    };
    assert_eq!(Some("someMethod"), with("someMethod").dehydrate_method());
    assert_eq!(Some("someMethod"), with("someMethod()").dehydrate_method());
}

#[rstest]
fn testCanCallCalculateFieldNameAsString() {
    let prop = live_prop(LivePropArgs {
        field_name: Some("field".to_owned()),
        ..LivePropArgs::default()
    });

    assert_eq!(
        "field",
        prop.calculate_field_name(&EmptyComponent, "fallback")
            .unwrap()
    );
}

#[rstest]
fn testCanCallCalculateFieldNameAsMethod() {
    let prop = live_prop(LivePropArgs {
        field_name: Some("fieldName()".to_owned()),
        ..LivePropArgs::default()
    });

    assert_eq!(
        "foo",
        prop.calculate_field_name(&FieldNameComponent, "fallback")
            .unwrap()
    );
}

#[rstest]
fn testCanCallCalculateFieldNameWhenNotSet() {
    assert_eq!(
        "fallback",
        LiveProp::default()
            .calculate_field_name(&EmptyComponent, "fallback")
            .unwrap()
    );
}

#[rstest]
fn testIsIdentityWritableAndWritablePaths() {
    let paths = |paths: &[&str]| Writable::Paths(paths.iter().map(|p| (*p).to_owned()).collect());
    let writable = |writable: Writable| {
        live_prop(LivePropArgs {
            writable,
            ..LivePropArgs::default()
        })
    };

    let live_prop1 = writable(Writable::Bool(true));
    assert!(live_prop1.is_identity_writable());
    assert_eq!(Vec::<String>::new(), live_prop1.writable_paths());

    let live_prop2 = writable(paths(&[LiveProp::IDENTITY, "bar"]));
    assert!(live_prop2.is_identity_writable());
    assert_eq!(vec!["bar"], live_prop2.writable_paths());

    let live_prop3 = writable(paths(&["bar"]));
    assert!(!live_prop3.is_identity_writable());
    assert_eq!(vec!["bar"], live_prop3.writable_paths());
}

#[rstest]
fn testUpdateFromParent() {
    let live_prop1 = LiveProp::default();
    assert!(!live_prop1.accept_updates_from_parent());

    let live_prop2 = live_prop(LivePropArgs {
        update_from_parent: true,
        ..LivePropArgs::default()
    });
    assert!(live_prop2.accept_updates_from_parent());
}
