//! Port of `Symfony\UX\Css\Tests\Golden\PandaCaseTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaCaseTest.php

use php_value::php_array;

use crate::golden::panda_case::PandaCase;

fn create_case(kind: &str, css: &str) -> PandaCase {
    PandaCase::from_array(&php_array! {
        "id" => "id",
        "kind" => kind,
        "config" => "fixture",
        "expected" => php_array! { "css" => css },
        "source" => php_array! { "file" => "file.test.ts" },
    })
}

#[test]
fn testTokenCssIgnoresTheWhitespaceAndLastSemicolonBeforeAClosingBrace() {
    let case = create_case(
        "token-css",
        "@layer tokens {\n  .dark {\n    --a: red\n                }\n        }\n}",
    );
    assert!(case.matches("@layer tokens {\n  .dark {\n    --a: red;\n}\n}\n}"));
    assert!(!case.matches("@layer tokens {\n  .dark {\n    --a: blue;\n}\n}\n}"));
    assert!(!case.matches("@layer tokens {\n  .light {\n    --a: red;\n}\n}\n}"));
}

#[test]
fn testOtherCasesMustMatchExactly() {
    let case = create_case(
        "rule-processor",
        "@layer utilities {\n  .c_red {\n    color: red;\n}\n}",
    );
    assert!(case.matches("@layer utilities {\n  .c_red {\n    color: red;\n}\n}"));
    assert!(!case.matches("@layer utilities {\n  .c_red {\n    color: red\n}\n}"));
}
