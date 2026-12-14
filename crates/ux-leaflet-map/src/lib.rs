//! Port of symfony/ux-leaflet-map: the Leaflet bridge of Symfony UX Map
//! (its options, renderer and renderer factory).
//!
//! Upstream: none

pub mod leaflet_options;
pub mod option;
pub mod renderer;

pub use leaflet_options::LeafletOptions;
use symfony_ux_map::{bridges, map_options_normalizer};

/// What installing the package does in PHP: `LeafletOptions` and
/// `LeafletRendererFactory` become loadable classes.
pub fn register() {
    map_options_normalizer::register_class(
        map_options_normalizer::LEAFLET_OPTIONS,
        LeafletOptions::from_array,
    );
    bridges::install_bridge("leaflet");
}
