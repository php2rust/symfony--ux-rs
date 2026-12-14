//! Port of `Symfony\UX\Map\Tests\Cluster\ClusterTest`.
//!
//! Upstream: symfony/ux-map tests/Cluster/ClusterTest.php

use symfony_ux_map::cluster::Cluster;

use crate::support::point;

#[test]
fn testAddPointAndGetCenter() {
    let mut cluster = Cluster::new(point(10.0, 20.0));

    let center = cluster.get_center().unwrap();
    assert_eq!(
        (10.0, 20.0),
        (center.get_latitude(), center.get_longitude())
    );

    cluster.add_point(point(12.0, 22.0));

    let center = cluster.get_center().unwrap();
    assert_eq!(
        (11.0, 21.0),
        (center.get_latitude(), center.get_longitude())
    );
}

#[test]
fn testGetPoints() {
    let point1 = point(10.0, 20.0);
    let point2 = point(12.0, 22.0);
    let mut cluster = Cluster::new(point1);
    cluster.add_point(point2);

    assert_eq!(&[point1, point2], cluster.get_points());
}

#[test]
fn testCount() {
    let mut cluster = Cluster::new(point(10.0, 20.0));
    assert_eq!(1, cluster.count());

    cluster.add_point(point(10.0, 20.0));
    assert_eq!(2, cluster.count());
}

#[test]
fn testIterator() {
    let first = point(10.0, 20.0);
    let second = point(12.0, 22.0);
    let mut cluster = Cluster::new(first);
    cluster.add_point(second);

    let points: Vec<_> = cluster.iter().copied().collect();
    assert_eq!(vec![first, second], points);
}

#[test]
fn testCreateCluster() {
    let cluster = Cluster::new(point(10.0, 20.0));

    assert_eq!(1, cluster.get_points().len());
    let center = cluster.get_center().unwrap();
    assert_eq!(
        (10.0, 20.0),
        (center.get_latitude(), center.get_longitude())
    );
}
