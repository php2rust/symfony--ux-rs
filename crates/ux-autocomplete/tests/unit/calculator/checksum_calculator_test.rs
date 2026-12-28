//! Port of `ChecksumCalculatorTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Unit/Calculator/ChecksumCalculatorTest.php

use php_value::{PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_ux_autocomplete::checksum::checksum_calculator::ChecksumCalculator;

#[fixture]
fn subject() -> ChecksumCalculator {
    ChecksumCalculator::new("s3cr3t")
}

fn calculate(subject: &ChecksumCalculator, data: &PhpArray, path: &str) -> String {
    subject.calculate_for_array(data, path.as_bytes()).unwrap()
}

#[test]
fn testCalculateChecksumWithAnEmptySecret() {
    let error = ChecksumCalculator::new("")
        .calculate_for_array(&php_array!["test" => "test"], b"/autocomplete/foo")
        .unwrap_err();

    assert_eq!("LogicException", error.class);
}

#[rstest]
fn testCalculateChecksumForArray(subject: ChecksumCalculator) {
    assert_eq!(
        "ExYweT4L8VQqISWjwKmJZ6+i0LZQaza2BAJ0whbN8Ck=",
        calculate(&subject, &php_array!["test" => "test"], "/autocomplete/foo"),
    );
}

#[rstest]
fn testCalculateTheSameChecksumForTheSameArrayButInDifferentOrder(subject: ChecksumCalculator) {
    assert_eq!(
        calculate(
            &subject,
            &php_array!["test" => "test", "test2" => "test2"],
            "/autocomplete/foo"
        ),
        calculate(
            &subject,
            &php_array!["test2" => "test2", "test" => "test"],
            "/autocomplete/foo"
        ),
    );
}

#[rstest]
fn testCalculateAnotherChecksumForAnotherPath(subject: ChecksumCalculator) {
    assert_ne!(
        calculate(&subject, &php_array!["test" => "test"], "/autocomplete/foo"),
        calculate(&subject, &php_array!["test" => "test"], "/autocomplete/bar"),
    );
}

#[rstest]
fn testCalculateAnotherChecksumForAFloatThanForAnInteger(subject: ChecksumCalculator) {
    assert_ne!(
        calculate(&subject, &php_array!["test" => 1], "/autocomplete/foo"),
        calculate(&subject, &php_array!["test" => 1.0], "/autocomplete/foo"),
    );
}
