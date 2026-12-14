//! PHP functions the map code calls that php-value does not have, written
//! from PHP's documented and observed behaviour: the same algorithm as
//! symfony-rs's `symfony_form::php::round()` and
//! `symfony_stopwatch::php::round()`.
//!
//! Upstream: none

/// Exact powers of ten as doubles.
const POWERS_OF_TEN: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// `round($value, $places)` in PHP's default mode (half away from zero),
/// for `$places` in `0..=22`.
///
/// The result is `n / 10^places` for the integer `n` whose half-way
/// points, computed as doubles, bracket the value. Values whose scaled
/// magnitude reaches 1e16 are returned unchanged, as PHP does.
pub fn round(value: f64, places: usize) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let Some(&scale) = POWERS_OF_TEN.get(places) else {
        return value;
    };
    let magnitude = value.abs();
    let mut n = (magnitude * scale).round();
    if n >= 1e16 {
        return value;
    }
    // The estimate is at most one away from the bracketing integer.
    if n > 0.0 && magnitude < (n - 0.5) / scale {
        n -= 1.0;
    } else if magnitude >= (n + 0.5) / scale {
        n += 1.0;
    }
    (n / scale).copysign(value)
}
