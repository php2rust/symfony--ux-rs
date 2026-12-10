//! Port of tests/Unit/Metadata/LivePropMetadataTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Metadata/LivePropMetadataTest.php

use php_pcre::Pcre;
use php_value::object::StdClass;
use php_value::value::new_object;
use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use rstest::{fixture, rstest};
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs};
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;

/// `new class { public function modifyProp(LiveProp $liveProp, string
/// $propertyName) { ... } }`: `modifyProp()` returns what `modify` makes
/// of the `LiveProp` object.
#[derive(Debug)]
struct ModifierComponent {
    modify: fn(&Object) -> Result<Value, Thrown>,
}

impl PhpObject for ModifierComponent {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["modifyProp".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("modifyProp") {
            return None;
        }
        let Some(Value::Object(live_prop)) = arguments.first() else {
            panic!("modifyProp() takes a LiveProp");
        };
        Some((self.modify)(live_prop))
    }
}

/// `new LivePropMetadata('propWithModifier', new LiveProp(modifier:
/// 'modifyProp'), null, false, false, null)`.
#[fixture]
fn live_prop_metadata() -> LivePropMetadata {
    let live_prop = LiveProp::new(LivePropArgs {
        modifier: Some("modifyProp".to_owned()),
        ..LivePropArgs::default()
    })
    .unwrap();
    LivePropMetadata::new("propWithModifier", live_prop, None)
}

/// `$this->expectExceptionMessageMatches($pattern)`.
fn matches(pattern: &str, message: &str) -> bool {
    Pcre::new(pattern.as_bytes())
        .unwrap()
        .is_match(message.as_bytes())
        .unwrap()
}

#[rstest]
fn testWithModifier(live_prop_metadata: LivePropMetadata) {
    let component = new_object(ModifierComponent {
        // $liveProp->withFieldName('customField')
        modify: |live_prop| {
            live_prop
                .call_method("withFieldName", &[Value::from("customField")])
                .unwrap()
        },
    });

    let live_prop_metadata = live_prop_metadata.with_modifier(Some(&component)).unwrap();

    assert_eq!(
        "customField",
        live_prop_metadata
            .calculate_field_name(&*component, "propWithModifier")
            .unwrap()
    );
}

#[rstest]
fn testWithModifierThrowsErrorIfNoMethodExistsInComponent(live_prop_metadata: LivePropMetadata) {
    let Value::Object(component) = StdClass::object(PhpArray::new()) else {
        unreachable!("an object");
    };

    let error = live_prop_metadata
        .with_modifier(Some(&component))
        .unwrap_err();

    assert_eq!("LogicException", error.class);
    assert!(matches(
        r#"/Method ".*::modifyProp\(\)" given in LiveProp "modifier" does not exist\./"#,
        &error.message.to_string_lossy()
    ));
}

#[rstest]
fn testWithModifierThrowsAnErrorIfModifierMethodDoesNotReturnLiveProp(
    live_prop_metadata: LivePropMetadata,
) {
    let component = new_object(ModifierComponent {
        modify: |_| Ok(Value::Bool(false)),
    });

    let error = live_prop_metadata
        .with_modifier(Some(&component))
        .unwrap_err();

    assert_eq!("LogicException", error.class);
    // sprintf('...%s...', preg_quote(LiveProp::class))
    assert!(matches(
        r#"/Method ".*::modifyProp\(\)" should return an instance of "Symfony\\UX\\LiveComponent\\Attribute\\LiveProp" \(given: "bool"\)\./"#,
        &error.message.to_string_lossy()
    ));
}
