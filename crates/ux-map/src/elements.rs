//! Port of `Symfony\UX\Map\Elements` and its subclasses.
//!
//! `Markers`, `Polygons`, `Polylines`, `Circles` and `Rectangles` are the
//! elements of one kind a map draws, in the order they were added, each one once
//! (an `\SplObjectStorage`: an element is the same object, compared by
//! identity).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Elements.php src/Markers.php src/Polygons.php src/Polylines.php src/Circles.php src/Rectangles.php

#![expect(
    clippy::disallowed_types,
    reason = "an element is an object that the map and the caller share (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value};

use crate::circle::Circle;
use crate::element::Element;
use crate::error::Error;
use crate::marker::Marker;
use crate::polygon::Polygon;
use crate::polyline::Polyline;
use crate::rectangle::Rectangle;

/// An element, or the id of one: `Element|string $elementOrId`.
#[derive(Debug)]
pub enum ElementOrId<'a, T> {
    /// The element object.
    Element(&'a Arc<T>),
    /// Its `id`.
    Id(&'a str),
}

impl<T> Clone for ElementOrId<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for ElementOrId<'_, T> {}

/// `abstract class Elements`.
#[derive(Debug, Clone)]
pub struct Elements<T> {
    elements: Vec<Arc<T>>,
}

impl<T> Default for Elements<T> {
    fn default() -> Self {
        Self {
            elements: Vec::new(),
        }
    }
}

impl<T: Element> Elements<T> {
    /// `new static($elements)`.
    #[must_use]
    pub fn new(elements: impl IntoIterator<Item = Arc<T>>) -> Self {
        let mut this = Self::default();
        for element in elements {
            this.add(element);
        }
        this
    }

    /// `add($element)`: an element already there keeps its place.
    pub fn add(&mut self, element: Arc<T>) -> &mut Self {
        if !self.elements.iter().any(|e| Arc::ptr_eq(e, &element)) {
            self.elements.push(element);
        }
        self
    }

    /// `remove($elementOrId)`.
    pub fn remove(&mut self, element_or_id: ElementOrId<'_, T>) -> &mut Self {
        let element = match element_or_id {
            ElementOrId::Element(element) => Some(Arc::clone(element)),
            ElementOrId::Id(id) => self.get_element_by_id(id),
        };
        if let Some(element) = element {
            self.elements.retain(|e| !Arc::ptr_eq(e, &element));
        }
        self
    }

    /// `getElementById($id)`: the first element with this id.
    fn get_element_by_id(&self, id: &str) -> Option<Arc<T>> {
        self.elements
            .iter()
            .find(|e| e.id().is_some_and(|i| i.as_bytes() == id.as_bytes()))
            .cloned()
    }

    /// `removeAll()`.
    pub fn remove_all(&mut self) -> &mut Self {
        self.elements.clear();
        self
    }

    /// The elements, in order.
    #[must_use]
    pub fn all(&self) -> &[Arc<T>] {
        &self.elements
    }

    /// `toArray()`: the list of the elements' arrays.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        PhpArray::list(self.elements.iter().map(|e| Value::Array(e.to_array())))
    }
}

/// `final class Markers extends Elements`.
pub type Markers = Elements<Marker>;
/// `final class Polygons extends Elements`.
pub type Polygons = Elements<Polygon>;
/// `final class Polylines extends Elements`.
pub type Polylines = Elements<Polyline>;
/// `final class Circles extends Elements`.
pub type Circles = Elements<Circle>;
/// `final class Rectangles extends Elements`.
pub type Rectangles = Elements<Rectangle>;

/// `static::fromArray($elements)` of the subclasses: each element made
/// with `from`.
///
/// # Errors
///
/// What `from` throws.
pub fn from_array<T: Element>(
    elements: &PhpArray,
    from: impl Fn(&Value) -> Result<T, Error>,
) -> Result<Elements<T>, Error> {
    let mut objects = Vec::new();
    for (_, element) in elements.iter() {
        objects.push(Arc::new(from(element)?));
    }
    Ok(Elements::new(objects))
}
