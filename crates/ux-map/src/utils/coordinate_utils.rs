//! Port of `Symfony\UX\Map\Utils\CoordinateUtils`: conversions between
//! decimal degrees and degrees, minutes and seconds.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Utils/CoordinateUtils.php

#![expect(
    clippy::cast_precision_loss,
    reason = "PHP converts the ints to floats in the arithmetic"
)]

use php_value::numeric::float_to_int;

use super::php::round;

/// `final class CoordinateUtils`.
#[derive(Debug, Clone, Copy)]
pub struct CoordinateUtils;

impl CoordinateUtils {
    /// `decimalToDMS($decimal)`: `[$degrees, $minutes, $seconds]`, with
    /// the seconds rounded to 6 places.
    #[must_use]
    pub fn decimal_to_dms(decimal: f64) -> (i64, i64, f64) {
        let sign: i64 = if decimal < 0.0 { -1 } else { 1 };
        let decimal = decimal.abs();
        let degrees = float_to_int(decimal).wrapping_mul(sign);
        let abs_degrees = degrees.wrapping_abs() as f64;
        let minutes = float_to_int((decimal - abs_degrees) * 60.0);
        let seconds = (decimal - abs_degrees - minutes as f64 / 60.0) * 3600.0;

        (degrees, minutes, round(seconds, 6))
    }

    /// `DMSToDecimal($degrees, $minutes, $seconds)`, rounded to 6 places.
    #[must_use]
    pub fn dms_to_decimal(degrees: i64, minutes: i64, seconds: f64) -> f64 {
        let sign: f64 = if degrees < 0 { -1.0 } else { 1.0 };
        let degrees = degrees.wrapping_abs();
        let decimal = degrees as f64 + minutes as f64 / 60.0 + seconds / 3600.0;

        round(decimal * sign, 6)
    }
}
