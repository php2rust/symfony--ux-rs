//! Port of `SizeParserTest`.
//!
//! Upstream: symfony/ux-upload tests/Util/SizeParserTest.php

use php_value::Value;
use rstest::rstest;
use symfony_ux_upload::util::size_parser;

#[rstest]
#[case::integer_zero(0, 0)]
#[case::integer_bytes(5_242_880, 5_242_880)]
#[case::string_without_unit("1024", 1024)]
#[case::string_zero("0", 0)]
#[case::kilobytes("5K", 5120)]
#[case::megabytes("100M", 104_857_600)]
#[case::gigabytes("2G", 2_147_483_648)]
#[case::terabytes("1T", 1_099_511_627_776)]
#[case::lowercase_kilobytes("1k", 1024)]
#[case::lowercase_megabytes("5m", 5_242_880)]
#[case::lowercase_gigabytes("1g", 1_073_741_824)]
#[case::lowercase_terabytes("1t", 1_099_511_627_776)]
fn testParsesASize(#[case] size: impl Into<Value>, #[case] bytes: i64) {
    assert_eq!(size_parser::parse(&size.into()).unwrap(), bytes);
}

#[rstest]
#[case::empty("")]
#[case::letters_only("abc")]
#[case::unknown_unit("5X")]
#[case::negative("-5M")]
#[case::decimal("5.5M")]
fn testRejectsAnInvalidSize(#[case] size: &str) {
    let error = size_parser::parse(&size.into()).unwrap_err();
    assert_eq!(
        error.class(),
        Some("Symfony\\UX\\Upload\\Exception\\InvalidArgumentException")
    );
}
