//! `Symfony\UX\Toolkit\Registry`: where kits come from (the kits shipped
//! with the Toolkit, or a GitHub repository).
//!
//! Upstream: none

pub mod git_hub_registry;
pub mod git_hub_registry_identity;
pub mod local_registry;
pub mod registry_factory;
pub mod registry_interface;
pub mod r#type;

pub use git_hub_registry::GitHubRegistry;
pub use git_hub_registry_identity::{GitHubRegistryIdentity, RE_GITHUB_KIT};
pub use local_registry::LocalRegistry;
pub use registry_factory::RegistryFactory;
pub use registry_interface::RegistryInterface;
pub use r#type::Type;
