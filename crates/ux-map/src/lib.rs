//! Port of symfony/ux-map: maps (center, zoom, markers, polygons,
//! polylines, circles, rectangles) rendered as the `<div>` of a Stimulus
//! controller by a bridge's renderer.
//!
//! Upstream: none

pub mod args;
pub mod bridges;
pub mod circle;
pub mod cluster;
pub mod config;
pub mod dependency_injection;
pub mod distance;
pub mod element;
pub mod elements;
pub mod error;
pub mod exception;
pub mod icon;
pub mod info_window;
pub mod live;
pub mod map;
pub mod map_options_interface;
pub mod map_options_normalizer;
pub mod marker;
pub mod php;
pub mod point;
pub mod polygon;
pub mod polyline;
pub mod rectangle;
pub mod renderer;
pub mod test;
pub mod twig;
pub mod utils;
pub mod ux_map_bundle;

pub use dependency_injection::service_objects::register_classes;
pub use error::Error;
pub use map::Map;
pub use point::Point;
