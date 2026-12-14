//! The `Symfony\UX\Map\Renderer` namespace: the renderers that turn a
//! [`Map`](crate::map::Map) into the `<div>` of a Stimulus controller,
//! and the factories that make them from DSNs.
//!
//! Upstream: none

pub mod abstract_renderer;
pub mod abstract_renderer_factory;
pub mod dsn;
pub mod null_renderer;
pub mod null_renderer_factory;
#[expect(
    clippy::module_inception,
    reason = "the module is the port of Renderer/Renderer.php"
)]
pub mod renderer;
pub mod renderer_factory_interface;
pub mod renderer_interface;
pub mod renderers;

pub use abstract_renderer::{AbstractRenderer, MapRenderer};
pub use abstract_renderer_factory::AbstractRendererFactory;
pub use dsn::Dsn;
pub use null_renderer::NullRenderer;
pub use null_renderer_factory::NullRendererFactory;
pub use renderer::Renderer;
pub use renderer_factory_interface::RendererFactoryInterface;
pub use renderer_interface::RendererInterface;
pub use renderers::Renderers;
