//! Port of `Symfony\UX\Map\Cluster\Cluster`: points and their center.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Cluster/Cluster.php

use std::slice::Iter;

use crate::error::Error;
use crate::point::Point;

/// `final class Cluster implements \Countable, \IteratorAggregate`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    points: Vec<Point>,
    sum_lat: f64,
    sum_lng: f64,
    count: i64,
}

impl Cluster {
    /// `new Cluster($initialPoint)`.
    #[must_use]
    pub fn new(initial_point: Point) -> Self {
        let mut this = Self {
            points: Vec::new(),
            sum_lat: 0.0,
            sum_lng: 0.0,
            count: 0,
        };
        this.add_point(initial_point);
        this
    }

    /// `addPoint($point)`.
    pub fn add_point(&mut self, point: Point) {
        self.points.push(point);
        self.sum_lat += point.get_latitude();
        self.sum_lng += point.get_longitude();
        self.count += 1;
    }

    /// `getCenter()`: the mean of the points.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the mean is not a point (never for
    /// points that are).
    #[expect(clippy::cast_precision_loss, reason = "PHP's int to float division")]
    pub fn get_center(&self) -> Result<Point, Error> {
        Point::new(
            self.sum_lat / self.count as f64,
            self.sum_lng / self.count as f64,
        )
    }

    /// `getPoints()`.
    #[must_use]
    pub fn get_points(&self) -> &[Point] {
        &self.points
    }

    /// `count()`.
    #[must_use]
    pub const fn count(&self) -> i64 {
        self.count
    }

    /// `getIterator()`.
    pub fn iter(&self) -> Iter<'_, Point> {
        self.points.iter()
    }
}

impl<'a> IntoIterator for &'a Cluster {
    type Item = &'a Point;
    type IntoIter = Iter<'a, Point>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
