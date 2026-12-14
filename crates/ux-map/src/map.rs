//! Port of `Symfony\UX\Map\Map`: what a map shows (center, zoom,
//! options, elements) and its array form for the Stimulus controller.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Map.php

#![expect(
    clippy::disallowed_types,
    reason = "elements and options are objects that the map and the caller share (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value, php_array};

use crate::args::{self, CONVERTED, Param};
use crate::circle::Circle;
use crate::elements::{Circles, ElementOrId, Elements, Markers, Polygons, Polylines, Rectangles};
use crate::error::Error;
use crate::map_options_interface::MapOptionsInterface;
use crate::map_options_normalizer;
use crate::marker::Marker;
use crate::point::Point;
use crate::polygon::Polygon;
use crate::polyline::Polyline;
use crate::rectangle::Rectangle;

/// `Map::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Map";

/// `new Map(...)`'s arguments.
#[derive(Debug, Clone, Default)]
pub struct MapArgs {
    /// `$rendererName`.
    pub renderer_name: Option<PhpString>,
    /// `$options`.
    pub options: Option<Arc<dyn MapOptionsInterface>>,
    /// `$center`.
    pub center: Option<Point>,
    /// `$zoom`.
    pub zoom: Option<f64>,
    /// `$fitBoundsToMarkers`.
    pub fit_bounds_to_markers: bool,
    /// `$markers`.
    pub markers: Vec<Arc<Marker>>,
    /// `$polygons`.
    pub polygons: Vec<Arc<Polygon>>,
    /// `$polylines`.
    pub polylines: Vec<Arc<Polyline>>,
    /// `$circles`.
    pub circles: Vec<Arc<Circle>>,
    /// `$rectangles`.
    pub rectangles: Vec<Arc<Rectangle>>,
    /// `$extra`.
    pub extra: PhpArray,
    /// `$minZoom`.
    pub min_zoom: Option<f64>,
    /// `$maxZoom`.
    pub max_zoom: Option<f64>,
}

/// `final class Map`.
#[derive(Debug, Clone)]
pub struct Map {
    renderer_name: Option<PhpString>,
    options: Option<Arc<dyn MapOptionsInterface>>,
    center: Option<Point>,
    zoom: Option<f64>,
    fit_bounds_to_markers: bool,
    markers: Markers,
    polygons: Polygons,
    polylines: Polylines,
    circles: Circles,
    rectangles: Rectangles,
    extra: PhpArray,
    min_zoom: Option<f64>,
    max_zoom: Option<f64>,
}

impl Default for Map {
    /// `new Map()`.
    fn default() -> Self {
        Self::build(MapArgs::default())
    }
}

impl Map {
    /// `new Map(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for zooms below 0 or out of order.
    pub fn from_args(args: MapArgs) -> Result<Self, Error> {
        let this = Self::build(args);
        this.validate_zooms()?;
        Ok(this)
    }

    /// The map of `args`, before the zoom checks.
    fn build(args: MapArgs) -> Self {
        Self {
            renderer_name: args.renderer_name,
            options: args.options,
            center: args.center,
            zoom: args.zoom,
            fit_bounds_to_markers: args.fit_bounds_to_markers,
            markers: Elements::new(args.markers),
            polygons: Elements::new(args.polygons),
            polylines: Elements::new(args.polylines),
            circles: Elements::new(args.circles),
            rectangles: Elements::new(args.rectangles),
            extra: args.extra,
            min_zoom: args.min_zoom,
            max_zoom: args.max_zoom,
        }
    }

    /// `getRendererName()`.
    #[must_use]
    pub const fn get_renderer_name(&self) -> Option<&PhpString> {
        self.renderer_name.as_ref()
    }

    /// `center($center)`.
    pub const fn center(&mut self, center: Point) -> &mut Self {
        self.center = Some(center);
        self
    }

    /// `zoom($zoom)`.
    ///
    /// # Errors
    ///
    /// As [`Map::from_args`].
    pub fn zoom(&mut self, zoom: f64) -> Result<&mut Self, Error> {
        self.zoom = Some(zoom);
        self.validate_zooms()?;
        Ok(self)
    }

    /// `minZoom($minZoom)`.
    ///
    /// # Errors
    ///
    /// As [`Map::from_args`].
    pub fn min_zoom(&mut self, min_zoom: f64) -> Result<&mut Self, Error> {
        self.min_zoom = Some(min_zoom);
        self.validate_zooms()?;
        Ok(self)
    }

    /// `maxZoom($maxZoom)`.
    ///
    /// # Errors
    ///
    /// As [`Map::from_args`].
    pub fn max_zoom(&mut self, max_zoom: f64) -> Result<&mut Self, Error> {
        self.max_zoom = Some(max_zoom);
        self.validate_zooms()?;
        Ok(self)
    }

    /// `fitBoundsToMarkers($enable)`.
    pub const fn fit_bounds_to_markers(&mut self, enable: bool) -> &mut Self {
        self.fit_bounds_to_markers = enable;
        self
    }

    /// `options($options)`.
    pub fn options(&mut self, options: Arc<dyn MapOptionsInterface>) -> &mut Self {
        self.options = Some(options);
        self
    }

    /// `getOptions()`.
    #[must_use]
    pub fn get_options(&self) -> Option<&Arc<dyn MapOptionsInterface>> {
        self.options.as_ref()
    }

    /// `hasOptions()`.
    #[must_use]
    pub const fn has_options(&self) -> bool {
        self.options.is_some()
    }

    /// `addMarker($marker)`.
    pub fn add_marker(&mut self, marker: impl Into<Arc<Marker>>) -> &mut Self {
        self.markers.add(marker.into());
        self
    }

    /// `removeMarker($markerOrId)`.
    pub fn remove_marker(&mut self, marker_or_id: ElementOrId<'_, Marker>) -> &mut Self {
        self.markers.remove(marker_or_id);
        self
    }

    /// `removeAllMarkers()`.
    pub fn remove_all_markers(&mut self) -> &mut Self {
        self.markers.remove_all();
        self
    }

    /// `addPolygon($polygon)`.
    pub fn add_polygon(&mut self, polygon: impl Into<Arc<Polygon>>) -> &mut Self {
        self.polygons.add(polygon.into());
        self
    }

    /// `removePolygon($polygonOrId)`.
    pub fn remove_polygon(&mut self, polygon_or_id: ElementOrId<'_, Polygon>) -> &mut Self {
        self.polygons.remove(polygon_or_id);
        self
    }

    /// `removeAllPolygons()`.
    pub fn remove_all_polygons(&mut self) -> &mut Self {
        self.polygons.remove_all();
        self
    }

    /// `addPolyline($polyline)`.
    pub fn add_polyline(&mut self, polyline: impl Into<Arc<Polyline>>) -> &mut Self {
        self.polylines.add(polyline.into());
        self
    }

    /// `removePolyline($polylineOrId)`.
    pub fn remove_polyline(&mut self, polyline_or_id: ElementOrId<'_, Polyline>) -> &mut Self {
        self.polylines.remove(polyline_or_id);
        self
    }

    /// `removeAllPolylines()`.
    pub fn remove_all_polylines(&mut self) -> &mut Self {
        self.polylines.remove_all();
        self
    }

    /// `addCircle($circle)`.
    pub fn add_circle(&mut self, circle: impl Into<Arc<Circle>>) -> &mut Self {
        self.circles.add(circle.into());
        self
    }

    /// `removeCircle($circleOrId)`.
    pub fn remove_circle(&mut self, circle_or_id: ElementOrId<'_, Circle>) -> &mut Self {
        self.circles.remove(circle_or_id);
        self
    }

    /// `removeAllCircles()`.
    pub fn remove_all_circles(&mut self) -> &mut Self {
        self.circles.remove_all();
        self
    }

    /// `addRectangle($rectangle)`.
    pub fn add_rectangle(&mut self, rectangle: impl Into<Arc<Rectangle>>) -> &mut Self {
        self.rectangles.add(rectangle.into());
        self
    }

    /// `removeRectangle($rectangleOrId)`.
    pub fn remove_rectangle(&mut self, rectangle_or_id: ElementOrId<'_, Rectangle>) -> &mut Self {
        self.rectangles.remove(rectangle_or_id);
        self
    }

    /// `removeAllRectangles()`.
    pub fn remove_all_rectangles(&mut self) -> &mut Self {
        self.rectangles.remove_all();
        self
    }

    /// `extra($extra)`.
    pub fn extra(&mut self, extra: PhpArray) -> &mut Self {
        self.extra = extra;
        self
    }

    /// `toArray()`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without a center or a zoom when
    /// `fitBoundsToMarkers` is off, and `MapOptionsNormalizer`'s errors.
    pub fn to_array(&self) -> Result<PhpArray, Error> {
        if !self.fit_bounds_to_markers {
            if self.center.is_none() {
                return Err(Error::invalid_argument(
                    "The map \"center\" must be explicitly set when not enabling \"fitBoundsToMarkers\" feature.",
                ));
            }

            if self.zoom.is_none() {
                return Err(Error::invalid_argument(
                    "The map \"zoom\" must be explicitly set when not enabling \"fitBoundsToMarkers\" feature.",
                ));
            }
        }

        let options = match &self.options {
            Some(options) => map_options_normalizer::normalize(options.as_ref())?,
            None => PhpArray::new(),
        };

        Ok(php_array![
            "center" => args::nullable(self.center.map(Point::to_array)),
            "zoom" => args::nullable(self.zoom),
            "fitBoundsToMarkers" => self.fit_bounds_to_markers,
            "options" => options,
            "markers" => self.markers.to_array(),
            "polygons" => self.polygons.to_array(),
            "polylines" => self.polylines.to_array(),
            "circles" => self.circles.to_array(),
            "rectangles" => self.rectangles.to_array(),
            // Send `null` if empty instead of `[]`, because Stimulus Controller values validation expect an Object,
            // and sending `(object) $this->extra` mess with LiveComponent hydration checksum validation
            "extra" => if self.extra.is_empty() { Value::Null } else { Value::Array(self.extra.clone()) },
            "minZoom" => args::nullable(self.min_zoom),
            "maxZoom" => args::nullable(self.max_zoom),
        ])
    }

    /// `Map::fromArray($map)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for elements that are not arrays, PHP's
    /// `TypeError` when a value is of the wrong type, the binding errors
    /// of `new self(...$map)`, and those of the options and elements.
    pub fn from_array(map: &PhpArray) -> Result<Self, Error> {
        let options = if args::isset(map, "options") {
            match args::get(map, "options") {
                Value::Array(o) if o.is_empty() => Some(None),
                other => {
                    let o = args::array(
                        &format!("{}::denormalize", map_options_normalizer::CLASS),
                        1,
                        "array",
                        &other,
                    )?;
                    Some(Some(map_options_normalizer::denormalize(o)?))
                }
            }
        } else {
            None
        };

        let center = if args::isset(map, "center") {
            Some(Point::from_value(&args::get(map, "center"))?)
        } else {
            None
        };

        let markers = elements(map, "markers", Marker::from_value)?;
        let polygons = elements(map, "polygons", Polygon::from_value)?;
        let polylines = elements(map, "polylines", Polyline::from_value)?;
        let circles = elements(map, "circles", Circle::from_value)?;
        let rectangles = elements(map, "rectangles", Rectangle::from_value)?;

        let mut bound = map.clone();
        for key in ["markers", "polygons", "polylines", "circles", "rectangles"] {
            bound.insert(key, Value::Array(PhpArray::new()));
        }
        if !args::isset(&bound, "extra") {
            bound.insert("extra", Value::Array(PhpArray::new()));
        }
        if matches!(options, Some(None)) {
            bound.insert("options", Value::Null);
        }

        let values = args::call(
            &format!("{CLASS}::__construct"),
            &[
                Param::optional("rendererName", "?string", Value::Null),
                Param::optional(
                    "options",
                    if matches!(options, Some(Some(_))) {
                        CONVERTED
                    } else {
                        "?Symfony\\UX\\Map\\MapOptionsInterface"
                    },
                    Value::Null,
                ),
                Param::optional(
                    "center",
                    if center.is_some() {
                        CONVERTED
                    } else {
                        "?Symfony\\UX\\Map\\Point"
                    },
                    Value::Null,
                ),
                Param::optional("zoom", "?float", Value::Null),
                Param::optional("fitBoundsToMarkers", "bool", Value::Bool(false)),
                Param::optional("markers", "array", Value::Array(PhpArray::new())),
                Param::optional("polygons", "array", Value::Array(PhpArray::new())),
                Param::optional("polylines", "array", Value::Array(PhpArray::new())),
                Param::optional("circles", "array", Value::Array(PhpArray::new())),
                Param::optional("rectangles", "array", Value::Array(PhpArray::new())),
                Param::optional("extra", "array", Value::Array(PhpArray::new())),
                Param::optional("minZoom", "?float", Value::Null),
                Param::optional("maxZoom", "?float", Value::Null),
            ],
            &bound,
        )?;

        Self::from_args(MapArgs {
            renderer_name: args::string(&values[0]),
            options: options.flatten(),
            center,
            zoom: args::float(&values[3]),
            fit_bounds_to_markers: values[4].is_truthy(),
            markers,
            polygons,
            polylines,
            circles,
            rectangles,
            extra: args::array_value(&values[10]),
            min_zoom: args::float(&values[11]),
            max_zoom: args::float(&values[12]),
        })
    }

    /// `validateZooms()`.
    fn validate_zooms(&self) -> Result<(), Error> {
        let invalid = |message: &str| Err(Error::invalid_argument(message));
        if self.zoom.is_some_and(|z| z < 0.0) {
            return invalid("The \"zoom\" must be greater than or equal to 0.");
        }

        if self.min_zoom.is_some_and(|z| z < 0.0) {
            return invalid("The \"minZoom\" must be greater than or equal to 0.");
        }

        if self.max_zoom.is_some_and(|z| z < 0.0) {
            return invalid("The \"maxZoom\" must be greater than or equal to 0.");
        }

        if let (Some(min), Some(max)) = (self.min_zoom, self.max_zoom)
            && min > max
        {
            return invalid("The \"minZoom\" must be less than or equal to \"maxZoom\".");
        }

        if let (Some(zoom), Some(min)) = (self.zoom, self.min_zoom)
            && zoom < min
        {
            return invalid("The \"zoom\" must be greater than or equal to \"minZoom\".");
        }

        if let (Some(zoom), Some(max)) = (self.zoom, self.max_zoom)
            && zoom > max
        {
            return invalid("The \"zoom\" must be less than or equal to \"maxZoom\".");
        }

        Ok(())
    }
}

/// `$map[$key] ??= []`, the check that it is an array, then
/// `array_map($class::fromArray(...), $map[$key])`.
fn elements<T>(
    map: &PhpArray,
    key: &str,
    from: impl Fn(&Value) -> Result<T, Error>,
) -> Result<Vec<Arc<T>>, Error> {
    let value = args::get(map, key);
    let list = match &value {
        Value::Null => return Ok(Vec::new()),
        Value::Array(list) => list,
        _ => {
            return Err(Error::invalid_argument(format!(
                "The \"{key}\" parameter must be an array."
            )));
        }
    };
    list.iter().map(|(_, e)| from(e).map(Arc::new)).collect()
}
