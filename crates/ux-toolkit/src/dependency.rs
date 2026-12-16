//! `Symfony\UX\Toolkit\Dependency`: what a kit or a recipe needs
//! installed (recipes, Composer packages, npm packages, importmap
//! entries).
//!
//! Upstream: none

pub mod constraint_version;
pub mod dependency_interface;
pub mod dependency_parser;
pub mod importmap_package_dependency;
pub mod npm_package_dependency;
pub mod php_package_dependency;
pub mod recipe_dependency;

pub use constraint_version::ConstraintVersion;
pub use dependency_interface::Dependency;
pub use dependency_parser::DependencyParser;
pub use importmap_package_dependency::ImportmapPackageDependency;
pub use npm_package_dependency::NpmPackageDependency;
pub use php_package_dependency::PhpPackageDependency;
pub use recipe_dependency::RecipeDependency;
