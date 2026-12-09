//! Port of tests/Unit/Util/ModelBindingParserTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Util/ModelBindingParserTest.php

use rstest::rstest;
use symfony_ux_live_component::util::model_binding_parser::{Binding, ModelBindingParser};

/// `['parent' => $parent, 'child' => $child]`.
fn binding(parent: &str, child: &str) -> Binding {
    Binding {
        child: child.to_owned(),
        parent: parent.to_owned(),
    }
}

#[rstest]
#[case::empty_string("", vec![])]
#[case::valid_but_empty_second_mode("foo:bar ", vec![binding("foo", "bar")])]
#[case::valid_without_colon_uses_value_default("foo ", vec![binding("foo", "value")])]
#[case::multiple_spaces_between_models(
    "foo    bar:baz",
    vec![binding("foo", "value"), binding("bar", "baz")]
)]
fn testParseAllValidStrings(#[case] input: &str, #[case] expected_bindings: Vec<Binding>) {
    let parser = ModelBindingParser;
    assert_eq!(expected_bindings, parser.parse(input).unwrap());
}

#[rstest]
fn testParseThrowsExceptionWithMultipleColons() {
    let parser = ModelBindingParser;
    let error = parser.parse("foo:bar:baz").unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
    assert!(
        String::from_utf8_lossy(error.message.as_bytes())
            .contains("Invalid value \"foo:bar:baz\" given for \"data-model\"")
    );
}
