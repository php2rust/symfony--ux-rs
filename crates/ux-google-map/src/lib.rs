//! Port of symfony/ux-google-map: the Google Maps bridge of Symfony UX
//! Map (its options, renderer and renderer factory).
//!
//! Upstream: none

pub mod google_options;
pub mod option;
pub mod renderer;

pub use google_options::GoogleOptions;
use symfony_ux_map::{bridges, map_options_normalizer};

/// What installing the package does in PHP: `GoogleOptions` and
/// `GoogleRendererFactory` become loadable classes.
pub fn register() {
    map_options_normalizer::register_class(
        map_options_normalizer::GOOGLE_OPTIONS,
        GoogleOptions::from_array,
    );
    bridges::install_bridge("google");
}
