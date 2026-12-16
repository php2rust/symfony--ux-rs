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

const fn array(entries: PhpArray) -> PhpArray {
    entries
}

#[rstest]
fn testCalculateChecksumForArray(subject: ChecksumCalculator) {
    assert_eq!(
        "tZ34YQKgpttqybzPws0YJCOHV1QtMjQeuyy+rszdhXU=",
        subject.calculate_for_array(&array(php_array!["test" => "test"])),
    );
}

#[rstest]
fn testCalculateTheSameChecksumForTheSameArrayButInDifferentOrder(subject: ChecksumCalculator) {
    assert_eq!(
        subject.calculate_for_array(&array(php_array!["test" => "test", "test2" => "test2"])),
        subject.calculate_for_array(&array(php_array!["test2" => "test2", "test" => "test"])),
    );
}
