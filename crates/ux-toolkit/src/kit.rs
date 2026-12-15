//! `Symfony\UX\Toolkit\Kit`: a kit of recipes and how it is read from
//! disk.
//!
//! Upstream: none

#[expect(clippy::module_inception, reason = "one module per upstream class")]
pub mod kit;
pub mod kit_context_runner;
pub mod kit_factory;
pub mod kit_manifest;
pub mod kit_synchronizer;
pub mod lint;

pub use kit::Kit;
pub use kit_context_runner::KitContextRunner;
pub use kit_factory::KitFactory;
pub use kit_manifest::KitManifest;
pub use kit_synchronizer::KitSynchronizer;
