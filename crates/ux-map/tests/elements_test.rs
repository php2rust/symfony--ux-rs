//! Port of `Symfony\UX\Map\Tests\ElementsTest`.
//!
//! Upstream: symfony/ux-map tests/ElementsTest.php

#![expect(
    clippy::disallowed_types,
    reason = "an element is an object that the map and the caller share (Arc)"
)]

use std::sync::Arc;

use php_value::PhpString;
use rstest::{fixture, rstest};
use symfony_ux_map::elements::{ElementOrId, Markers};
use symfony_ux_map::marker::Marker;
use symfony_ux_map::point::Point;

/// `new Marker(position: new Point($at, $at), title: $title, id: $id)`.
fn marker(at: f64, title: &str, id: Option<&str>) -> Arc<Marker> {
    Arc::new(Marker {
        title: Some(PhpString::from(title)),
        id: id.map(PhpString::from),
        ..Marker::new(Point::new(at, at).unwrap())
    })
}

/// `array_column($markers->toArray(), 'title')`.
fn titles(markers: &Markers) -> Vec<String> {
    markers
        .to_array()
        .values()
        .map(|marker| {
            let title = marker.as_array().unwrap().get(&"title".into()).unwrap();
            title
                .to_php_string()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// Two markers with the same id.
struct Duplicated {
    first: Arc<Marker>,
    markers: Markers,
}

#[fixture]
fn duplicated() -> Duplicated {
    let first = marker(1.0, "first", Some("duplicated"));
    let second = marker(2.0, "second", Some("duplicated"));
    Duplicated {
        markers: Markers::new([Arc::clone(&first), second]),
        first,
    }
}

#[rstest]
fn testRemoveByIdRemovesTheFirstElementAddedWithThatId(mut duplicated: Duplicated) {
    duplicated.markers.remove(ElementOrId::Id("duplicated"));

    assert_eq!(vec!["second"], titles(&duplicated.markers));
}

#[rstest]
fn testRemoveByIdThenAgainRemovesTheRemainingElement(mut duplicated: Duplicated) {
    duplicated
        .markers
        .remove(ElementOrId::Id("duplicated"))
        .remove(ElementOrId::Id("duplicated"));

    assert!(duplicated.markers.to_array().is_empty());
}

#[test]
fn testRemoveByUnknownIdDoesNothing() {
    let mut markers = Markers::new([marker(1.0, "first", Some("marker1"))]);

    markers.remove(ElementOrId::Id("unknown"));

    assert_eq!(1, markers.to_array().len());
}

#[test]
fn testRemoveByObjectThenAddAgain() {
    let first = marker(1.0, "first", Some("marker1"));
    let mut markers = Markers::new([Arc::clone(&first), marker(2.0, "second", Some("marker2"))]);

    markers
        .remove(ElementOrId::Element(&first))
        .add(Arc::clone(&first));

    assert_eq!(vec!["second", "first"], titles(&markers));
}

#[rstest]
fn testRemoveByObjectThenRemoveByItsIdDoesNotRemoveAnotherElement(mut duplicated: Duplicated) {
    duplicated
        .markers
        .remove(ElementOrId::Element(&duplicated.first))
        .remove(ElementOrId::Id("duplicated"));

    assert!(duplicated.markers.to_array().is_empty());
}

#[test]
fn testRemoveAnElementThatWasNeverAdded() {
    let mut markers = Markers::new([marker(1.0, "first", Some("marker1"))]);

    markers.remove(ElementOrId::Element(&marker(2.0, "other", Some("marker1"))));

    assert_eq!(vec!["first"], titles(&markers));
}

#[test]
fn testRemoveAllThenAddAgain() {
    let first = marker(1.0, "first", Some("marker1"));
    let mut markers = Markers::new([Arc::clone(&first)]);

    markers
        .remove_all()
        .add(first)
        .remove(ElementOrId::Id("marker1"));

    assert!(markers.to_array().is_empty());
}

#[test]
fn testTheSameElementAddedTwiceIsStoredOnce() {
    let first = marker(1.0, "first", Some("marker1"));
    let mut markers = Markers::new([Arc::clone(&first)]);

    markers.add(first);

    assert_eq!(1, markers.to_array().len());

    markers.remove(ElementOrId::Id("marker1"));

    assert!(markers.to_array().is_empty());
}

#[test]
fn testElementsWithoutIdAreKept() {
    let mut markers = Markers::new([marker(1.0, "first", None), marker(2.0, "second", None)]);

    markers.remove(ElementOrId::Id("marker1"));

    assert_eq!(vec!["first", "second"], titles(&markers));
}
