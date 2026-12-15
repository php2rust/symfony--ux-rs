//! Upstream: symfony/ux-toolkit tests/Component/PhpStanTypeValidatorTest.php

use rstest::rstest;
use symfony_ux_toolkit::component::PhpStanTypeValidator;

#[rstest]
#[case("string")]
#[case("boolean")]
#[case("number")]
#[case("int|null")]
#[case("'default'|'line'")]
#[case("'default'|'secondary'|'destructive'|'outline'|'ghost'|'link'")]
#[case("string|array<string>|null")]
fn testValidTypesAreAccepted(#[case] r#type: &str) {
    assert!(PhpStanTypeValidator::new().is_valid(r#type));
}

#[rstest]
#[case::empty("")]
#[case::trailing_pipe("string|")]
#[case::unbalanced_generic("array<string")]
#[case::trailing_const_pipe("'default'|")]
fn testInvalidTypesAreRejected(#[case] r#type: &str) {
    assert!(!PhpStanTypeValidator::new().is_valid(r#type));
}
