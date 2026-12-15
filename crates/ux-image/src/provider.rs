//! `src/Provider`: the image providers, their factories and the DSN that
//! picks one.
//!
//! Upstream: none

pub mod abstract_provider_factory;
pub mod bridges;
pub mod dsn;
pub mod null_provider;
pub mod null_provider_factory;
pub mod path_encoder;
pub mod provider_factory_interface;
pub mod provider_interface;
pub mod provider_resolver;

pub use abstract_provider_factory::AbstractProviderFactory;
pub use dsn::Dsn;
pub use null_provider::NullProvider;
pub use null_provider_factory::NullProviderFactory;
pub use path_encoder::PathEncoder;
pub use provider_factory_interface::{ProviderFactoryInterface, SharedProviderFactory};
pub use provider_interface::{ProviderInterface, SharedProvider};
pub use provider_resolver::ProviderResolver;
