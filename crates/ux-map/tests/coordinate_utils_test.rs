//! Port of `Symfony\UX\Map\Tests\Utils\CoordinateUtilsTest`.
//!
//! Upstream: symfony/ux-map tests/Utils/CoordinateUtilsTest.php

use symfony_ux_map::utils::CoordinateUtils;

#[test]
fn testDecimalToDMSConvertsCorrectly() {
    let (degrees, minutes, seconds) = CoordinateUtils::decimal_to_dms(48.858_844_3);
    assert_eq!(
        (48, 51, 31.839_48_f64.to_bits()),
        (degrees, minutes, seconds.to_bits())
    );
}

#[test]
fn testDecimalToDMSHandlesNegativeValues() {
    let (degrees, minutes, seconds) = CoordinateUtils::decimal_to_dms(-48.858_844_3);
    assert_eq!(
        (-48, 51, 31.839_48_f64.to_bits()),
        (degrees, minutes, seconds.to_bits())
    );
}

#[test]
fn testDMSToDecimalConvertsCorrectly() {
    let result = CoordinateUtils::dms_to_decimal(48, 51, 31.8388);
    assert_eq!(48.858_844_f64.to_bits(), result.to_bits());
}

#[test]
fn testDMSToDecimalHandlesNegativeValues() {
    let result = CoordinateUtils::dms_to_decimal(-48, 51, 31.8388);
    assert_eq!((-48.858_844_f64).to_bits(), result.to_bits());
}

#[test]
fn testDMSToDecimalHandlesZeroValues() {
    let result = CoordinateUtils::dms_to_decimal(0, 0, 0.0);
    assert_eq!(0.0_f64.to_bits(), result.to_bits());
}
