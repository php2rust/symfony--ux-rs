//! Port of `Symfony\UX\Map\Twig\MapRuntime` (internal): `ux_map()` and
//! the `UX:Map` component render a map, either a [`Map`] given whole or
//! one made from its parts (center, zoom, markers...).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Twig/MapRuntime.php

#![expect(
    clippy::disallowed_types,
    reason = "the renderer is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value};
use twig::runtime::{Call, R};
use twig_html_extra::runtime::html_attr_value;

use crate::args::{self, CONVERTED, Param};
use crate::circle::Circle;
use crate::error::Error;
use crate::map::{self, Map};
use crate::marker::Marker;
use crate::php::MapObject;
use crate::point::Point;
use crate::polygon::Polygon;
use crate::polyline::Polyline;
use crate::rectangle::Rectangle;
use crate::renderer::renderer_interface::RendererInterface;

/// `MapRuntime::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Twig\\MapRuntime";

/// The parameters of `renderMap()`, in order.
const RENDER_MAP_PARAMS: [&str; 12] = [
    "map",
    "attributes",
    "center",
    "zoom",
    "markers",
    "polygons",
    "polylines",
    "circles",
    "rectangles",
    "minZoom",
    "maxZoom",
    "fitBoundsToMarkers",
];

/// The arguments of `renderMap()`.
#[derive(Debug, Clone, Default)]
pub struct RenderMapArguments {
    /// `$map`: a `Map` object.
    pub map: Option<Value>,
    /// `$attributes`.
    pub attributes: PhpArray,
    /// `$center`.
    pub center: Option<PhpArray>,
    /// `$zoom`.
    pub zoom: Option<f64>,
    /// `$markers`.
    pub markers: Option<PhpArray>,
    /// `$polygons`.
    pub polygons: Option<PhpArray>,
    /// `$polylines`.
    pub polylines: Option<PhpArray>,
    /// `$circles`.
    pub circles: Option<PhpArray>,
    /// `$rectangles`.
    pub rectangles: Option<PhpArray>,
    /// `$minZoom`.
    pub min_zoom: Option<f64>,
    /// `$maxZoom`.
    pub max_zoom: Option<f64>,
    /// `$fitBoundsToMarkers`.
    pub fit_bounds_to_markers: Option<bool>,
}

impl RenderMapArguments {
    /// The arguments of `renderMap(...$values)`, one value per
    /// parameter, checked against the parameters' types.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a value of the wrong type.
    pub fn from_values(values: &[Value]) -> Result<Self, Error> {
        let function = format!("{CLASS}::renderMap");
        let value = |index: usize| values.get(index).cloned().unwrap_or_default();
        let typed = |index: usize, ty: &str| {
            args::typed(
                &function,
                index + 1,
                RENDER_MAP_PARAMS[index],
                ty,
                &value(index),
            )
        };
        let array = |index: usize| -> Result<Option<PhpArray>, Error> {
            Ok(match typed(index, "?array")? {
                Value::Array(array) => Some(array),
                _ => None,
            })
        };
        let float = |index: usize| -> Result<Option<f64>, Error> {
            Ok(args::float(&typed(index, "?float")?))
        };

        let map = match value(0) {
            Value::Null => None,
            map if MapObject::of(&map).is_some() => Some(map),
            other => {
                return Err(args::type_error(
                    &function,
                    1,
                    "map",
                    &format!("?{}", map::CLASS),
                    &other,
                ));
            }
        };
        let attributes = args::array_value(&typed(1, "array")?);
        Ok(Self {
            map,
            attributes,
            center: array(2)?,
            zoom: float(3)?,
            markers: array(4)?,
            polygons: array(5)?,
            polylines: array(6)?,
            circles: array(7)?,
            rectangles: array(8)?,
            min_zoom: float(9)?,
            max_zoom: float(10)?,
            fit_bounds_to_markers: match typed(11, "?bool")? {
                Value::Bool(enable) => Some(enable),
                _ => None,
            },
        })
    }
}

/// `final class MapRuntime implements RuntimeExtensionInterface`.
#[derive(Debug, Clone)]
pub struct MapRuntime {
    renderer: Arc<dyn RendererInterface>,
}

/// Whether an optional array is set and not empty (`$markers || ...`).
fn non_empty(array: Option<&PhpArray>) -> bool {
    array.is_some_and(|array| !array.is_empty())
}

/// Whether an optional float is set and not zero (`$minZoom || ...`).
fn non_zero(float: Option<f64>) -> bool {
    float.is_some_and(|float| float != 0.0)
}

/// Adds each element of `elements` to the map, made by `from`.
fn add_each<T>(
    map: &mut Map,
    elements: Option<&PhpArray>,
    from: fn(&Value) -> Result<T, Error>,
    add: fn(&mut Map, T),
) -> Result<(), Error> {
    for element in elements.into_iter().flat_map(PhpArray::values) {
        add(map, from(element)?);
    }
    Ok(())
}

impl MapRuntime {
    /// `new MapRuntime($renderer)`.
    #[must_use]
    pub const fn new(renderer: Arc<dyn RendererInterface>) -> Self {
        Self { renderer }
    }

    /// `renderMap(...)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when both a map and its parts are
    /// given, the errors of the elements' `fromArray()` and of the zoom
    /// checks, `htmlAttrValue()`'s, and the renderer's.
    pub fn render_map(&self, arguments: &RenderMapArguments) -> Result<String, Error> {
        let mut attributes = PhpArray::new();
        for (key, value) in arguments.attributes.iter() {
            let name = match key {
                Key::Int(int) => int.to_string().into_bytes(),
                Key::Str(name) => name.as_bytes().to_vec(),
            };
            // "false" marks an omitted attribute, as the renderer expects.
            let value = html_attr_value(&name, value)?.map_or(Value::Bool(false), |value| {
                Value::String(PhpString::from(value))
            });
            attributes.insert(key.clone(), value);
        }

        if let Some(map) = &arguments.map {
            if arguments.center.is_some()
                || arguments.zoom.is_some()
                || non_empty(arguments.markers.as_ref())
                || non_empty(arguments.polygons.as_ref())
                || non_empty(arguments.polylines.as_ref())
                || non_empty(arguments.circles.as_ref())
                || non_empty(arguments.rectangles.as_ref())
                || non_zero(arguments.min_zoom)
                || non_zero(arguments.max_zoom)
                || arguments.fit_bounds_to_markers.is_some()
            {
                return Err(Error::new(
                    "InvalidArgumentException",
                    "It is not allowed to pass both a Map object and other parameters (like \"center\", \"zoom\", \"markers\", etc...) to the \"renderMap\" method. Please use either a Map object or the individual parameters.",
                ));
            }

            let Some(map) = MapObject::of(map) else {
                return Err(Error::new("TypeError", "A Map object was expected."));
            };
            let mut map = map.lock();
            return self.renderer.render_map(&mut map, &attributes);
        }

        let mut map = Map::default();
        add_each(
            &mut map,
            arguments.markers.as_ref(),
            Marker::from_value,
            |map, marker| {
                map.add_marker(marker);
            },
        )?;
        add_each(
            &mut map,
            arguments.polygons.as_ref(),
            Polygon::from_value,
            |map, polygon| {
                map.add_polygon(polygon);
            },
        )?;
        add_each(
            &mut map,
            arguments.polylines.as_ref(),
            Polyline::from_value,
            |map, polyline| {
                map.add_polyline(polyline);
            },
        )?;
        add_each(
            &mut map,
            arguments.circles.as_ref(),
            Circle::from_value,
            |map, circle| {
                map.add_circle(circle);
            },
        )?;
        add_each(
            &mut map,
            arguments.rectangles.as_ref(),
            Rectangle::from_value,
            |map, rectangle| {
                map.add_rectangle(rectangle);
            },
        )?;
        if let Some(center) = &arguments.center {
            map.center(Point::from_array(center)?);
        }
        if let Some(zoom) = arguments.zoom {
            map.zoom(zoom)?;
        }
        if let Some(min_zoom) = arguments.min_zoom {
            map.min_zoom(min_zoom)?;
        }
        if let Some(max_zoom) = arguments.max_zoom {
            map.max_zoom(max_zoom)?;
        }
        if let Some(enable) = arguments.fit_bounds_to_markers {
            map.fit_bounds_to_markers(enable);
        }

        self.renderer.render_map(&mut map, &attributes)
    }

    /// `render($args)`: the `UX:Map` component's props; the map's
    /// parameters go to `renderMap()`, the other props are the HTML
    /// attributes.
    ///
    /// # Errors
    ///
    /// The binding errors of `renderMap(...$map, attributes: $attributes)`
    /// and [`MapRuntime::render_map`]'s.
    pub fn render(&self, props: &PhpArray) -> Result<String, Error> {
        let mut named = PhpArray::new();
        let mut attributes = PhpArray::new();
        for (key, value) in props.iter() {
            let is_map_parameter = matches!(key, Key::Str(name)
                if RENDER_MAP_PARAMS.iter().any(|p| *p != "attributes" && p.as_bytes() == name.as_bytes()));
            if is_map_parameter {
                named.insert(key.clone(), value.clone());
            } else {
                attributes.insert(key.clone(), value.clone());
            }
        }
        named.insert("attributes", Value::Array(attributes));

        let params: Vec<Param> = RENDER_MAP_PARAMS
            .iter()
            .map(|name| {
                Param::optional(
                    name,
                    CONVERTED,
                    if *name == "attributes" {
                        Value::Array(PhpArray::new())
                    } else {
                        Value::Null
                    },
                )
            })
            .collect();
        let values = args::call(&format!("{CLASS}::renderMap"), &params, &named)?;
        self.render_map(&RenderMapArguments::from_values(&values)?)
    }
}

/// The `ux_map` function:
/// `getRuntime(MapRuntime::class)->renderMap(...)`.
///
/// # Errors
///
/// The runtime's errors, as Twig errors.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of a Twig function callable"
)]
pub fn ux_map_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let arguments = RenderMapArguments::from_values(&arguments).map_err(twig_error)?;
    let runtime = call.env.runtime_of::<MapRuntime>(CLASS)?;
    let html = runtime.render_map(&arguments).map_err(twig_error)?;
    Ok(Value::String(PhpString::from(html)))
}

/// A package error as a Twig error (the exception it is).
#[must_use]
pub fn twig_error(error: Error) -> twig::Error {
    twig::Error::exception(error.class, error.message)
}
