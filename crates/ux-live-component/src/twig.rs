//! The `Symfony\UX\LiveComponent\Twig` namespace: the template map that
//! hides template names from the browser and its cache warmer, the
//! extension and its runtime.
//!
//! Upstream: none

pub mod deterministic_twig_id_calculator;
pub mod live_component_extension;
pub mod live_component_runtime;
pub mod template_cache_warmer;
pub mod template_map;

use php_value::Thrown;
use symfony_cache::exception::Exception;
pub use template_cache_warmer::TemplateCacheWarmer;
pub use template_map::TemplateMap;

/// A cache error as the PHP exception it is: the component's own with
/// its class, else a `RuntimeException`.
fn thrown(error: &psr_cache::Throwable) -> Thrown {
    let class = Exception::of(&**error).map_or("RuntimeException", Exception::class);
    Thrown::new(class, error.to_string(), 0)
}
