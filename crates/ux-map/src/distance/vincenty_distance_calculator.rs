//! Port of `Symfony\UX\Map\Distance\VincentyDistanceCalculator`:
//! Vincenty's formula, on the WGS-84 ellipsoid.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Distance/VincentyDistanceCalculator.php

#![expect(
    clippy::suboptimal_flops,
    reason = "PHP computes a * b + c with two roundings; mul_add and powi would change results"
)]

use std::cmp::Ordering;

use crate::distance::deg2rad;
use crate::distance::distance_calculator_interface::DistanceCalculatorInterface;
use crate::error::Error;
use crate::point::Point;

/// Major axis, in meters.
const A: f64 = 6_378_137.0;
/// Flattening.
const F: f64 = 1.0 / 298.257_223_563;
/// Minor axis, in meters.
const B: f64 = 6_356_752.314_245;

/// `final class VincentyDistanceCalculator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VincentyDistanceCalculator;

impl DistanceCalculatorInterface for VincentyDistanceCalculator {
    fn calculate_distance(&self, point1: &Point, point2: &Point) -> Result<f64, Error> {
        let phi1 = deg2rad(point1.get_latitude());
        let phi2 = deg2rad(point2.get_latitude());
        let lambda1 = deg2rad(point1.get_longitude());
        let lambda2 = deg2rad(point2.get_longitude());

        let l = lambda2 - lambda1;
        let u1 = ((1.0 - F) * phi1.tan()).atan();
        let u2 = ((1.0 - F) * phi2.tan()).atan();
        let sin_u1 = u1.sin();
        let cos_u1 = u1.cos();
        let sin_u2 = u2.sin();
        let cos_u2 = u2.cos();

        let mut lambda = l;
        let mut iter_limit = 100;
        let (mut sin_sigma, mut cos_sigma, mut sigma, mut cos_sq_alpha, mut cos2_sigma_m);
        loop {
            let sin_lambda = lambda.sin();
            let cos_lambda = lambda.cos();
            sin_sigma = ((cos_u2 * sin_lambda).powf(2.0)
                + (cos_u1 * sin_u2 - sin_u1 * cos_u2 * cos_lambda).powf(2.0))
            .sqrt();

            if sin_sigma == 0.0 {
                return Ok(0.0);
            }

            cos_sigma = sin_u1 * sin_u2 + cos_u1 * cos_u2 * cos_lambda;
            sigma = sin_sigma.atan2(cos_sigma);
            let sin_alpha = cos_u1 * cos_u2 * sin_lambda / sin_sigma;
            cos_sq_alpha = 1.0 - sin_alpha * sin_alpha;
            cos2_sigma_m = if cos_sq_alpha == 0.0 {
                0.0
            } else {
                cos_sigma - 2.0 * sin_u1 * sin_u2 / cos_sq_alpha
            };
            let c = F / 16.0 * cos_sq_alpha * (4.0 + F * (4.0 - 3.0 * cos_sq_alpha));
            let lambda_prev = lambda;
            lambda = l
                + (1.0 - c)
                    * F
                    * sin_alpha
                    * (sigma
                        + c * sin_sigma
                            * (cos2_sigma_m
                                + c * cos_sigma * (-1.0 + 2.0 * cos2_sigma_m * cos2_sigma_m)));
            // `while (abs($lambda - $lambdaPrev) > 1e-12 && ...)`: NAN stops too.
            if (lambda - lambda_prev).abs().partial_cmp(&1e-12) != Some(Ordering::Greater) {
                break;
            }
            iter_limit -= 1;
            if iter_limit <= 0 {
                break;
            }
        }

        if iter_limit == 0 {
            return Err(Error::new(
                "RuntimeException",
                "Vincenty formula failed to converge.",
            ));
        }

        let u_sq = cos_sq_alpha * (A * A - B * B) / (B * B);
        let a_coeff =
            1.0 + u_sq / 16384.0 * (4096.0 + u_sq * (-768.0 + u_sq * (320.0 - 175.0 * u_sq)));
        let b_coeff = u_sq / 1024.0 * (256.0 + u_sq * (-128.0 + u_sq * (74.0 - 47.0 * u_sq)));
        let delta_sigma = b_coeff
            * sin_sigma
            * (cos2_sigma_m
                + b_coeff / 4.0
                    * (cos_sigma * (-1.0 + 2.0 * cos2_sigma_m * cos2_sigma_m)
                        - b_coeff / 6.0
                            * cos2_sigma_m
                            * (-3.0 + 4.0 * sin_sigma * sin_sigma)
                            * (-3.0 + 4.0 * cos2_sigma_m * cos2_sigma_m)));

        Ok(B * a_coeff * (sigma - delta_sigma))
    }
}
