//! Port of `Symfony\UX\Map\Tests\Distance\DistanceUnitTest`.
//!
//! Upstream: symfony/ux-map tests/Distance/DistanceUnitTest.php

#![expect(
    clippy::unreadable_literal,
    reason = "upstream's coordinates, written as in PHP"
)]

use rstest::rstest;
use symfony_ux_map::distance::distance_unit::DistanceUnit;

#[test]
fn testConversionFactorIsPositive() {
    for unit in DistanceUnit::CASES {
        assert!(unit.get_conversion_factor() > 0.0, "{unit:?}");
    }
}

#[test]
fn testConversionFactorToMeterIsSameAsConversionFactor() {
    for unit in DistanceUnit::CASES {
        assert_eq!(
            unit.get_conversion_factor().to_bits(),
            unit.get_conversion_factor_to(DistanceUnit::Meter).to_bits(),
            "{unit:?}"
        );
    }
}

#[rstest]
#[case::kilometer_to_kilometer(DistanceUnit::Kilometer, DistanceUnit::Kilometer, 1.0)]
#[case::kilometer_to_meter(DistanceUnit::Kilometer, DistanceUnit::Meter, 1000.0)]
#[case::kilometer_to_mile(DistanceUnit::Kilometer, DistanceUnit::Mile, 0.621371)]
#[case::kilometer_to_nautical_mile(DistanceUnit::Kilometer, DistanceUnit::NauticalMile, 0.539957)]
#[case::meter_to_kilometer(DistanceUnit::Meter, DistanceUnit::Kilometer, 0.001)]
#[case::meter_to_meter(DistanceUnit::Meter, DistanceUnit::Meter, 1.0)]
#[case::meter_to_mile(DistanceUnit::Meter, DistanceUnit::Mile, 0.000621371)]
#[case::meter_to_nautical_mile(DistanceUnit::Meter, DistanceUnit::NauticalMile, 0.000539957)]
#[case::mile_to_kilometer(DistanceUnit::Mile, DistanceUnit::Kilometer, 1.609344)]
#[case::mile_to_meter(DistanceUnit::Mile, DistanceUnit::Meter, 1609.344)]
#[case::mile_to_mile(DistanceUnit::Mile, DistanceUnit::Mile, 1.0)]
#[case::mile_to_nautical_mile(DistanceUnit::Mile, DistanceUnit::NauticalMile, 0.868976)]
#[case::nautical_mile_to_kilometer(DistanceUnit::NauticalMile, DistanceUnit::Kilometer, 1.852)]
#[case::nautical_mile_to_meter(DistanceUnit::NauticalMile, DistanceUnit::Meter, 1852.0)]
#[case::nautical_mile_to_mile(DistanceUnit::NauticalMile, DistanceUnit::Mile, 1.15078)]
#[case::nautical_mile_to_nautical_mile(DistanceUnit::NauticalMile, DistanceUnit::NauticalMile, 1.0)]
fn testConversionFactorFrom(
    #[case] unit: DistanceUnit,
    #[case] other_unit: DistanceUnit,
    #[case] expected: f64,
) {
    let actual = unit.get_conversion_factor_from(other_unit);
    assert!((expected - actual).abs() <= 0.001, "{expected} vs {actual}");
}
