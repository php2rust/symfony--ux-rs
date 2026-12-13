//! The enums of tests/Fixtures/Enum, declared to the serializer's enum
//! registry once.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "enum cases are shared singletons (Arc)"
)]

use std::sync::{Arc, OnceLock};

use php_value::{Object, Value};
use symfony_serializer::php::register_enum;

/// The namespace of tests/Fixtures/Enum.
pub const ENUM_NAMESPACE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Enum\\";

/// The cases of `tests/Fixtures/Enum/{IntEnum, StringEnum, ZeroIntEnum,
/// EmptyStringEnum, ColorEnum}.php`, declared once (enum cases are singletons).
pub fn enum_cases(name: &str) -> Vec<Object> {
    static ENUMS: OnceLock<Vec<(&'static str, Vec<Object>)>> = OnceLock::new();
    let enums = ENUMS.get_or_init(|| {
        let declare = |name: &'static str, cases: Vec<(&str, Value)>| {
            let cases: Vec<(String, Option<Value>)> = cases
                .into_iter()
                .map(|(case, value)| (case.to_owned(), Some(value)))
                .collect();
            (
                name,
                register_enum(&format!("{ENUM_NAMESPACE}{name}"), &cases, &[]),
            )
        };
        vec![
            declare(
                "IntEnum",
                vec![("HIGH", Value::Int(10)), ("LOW", Value::Int(1))],
            ),
            declare(
                "StringEnum",
                vec![
                    ("PENDING", Value::from("pending")),
                    ("ACTIVE", Value::from("active")),
                ],
            ),
            declare("ZeroIntEnum", vec![("ZERO", Value::Int(0))]),
            declare("EmptyStringEnum", vec![("EMPTY", Value::from(""))]),
            declare(
                "ColorEnum",
                vec![("Green", Value::from("green")), ("Red", Value::from("red"))],
            ),
        ]
    });
    enums
        .iter()
        .find(|(enum_name, _)| *enum_name == name)
        .map(|(_, cases)| cases.clone())
        .unwrap()
}

/// `Enum::CASE` (the case at `index` in the enum's declaration).
pub fn enum_case(name: &str, index: usize) -> Value {
    Value::Object(Arc::clone(&enum_cases(name)[index]))
}
