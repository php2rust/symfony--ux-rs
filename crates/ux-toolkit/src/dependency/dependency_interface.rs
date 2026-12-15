//! `DependencyInterface`: one dependency of a kit or a recipe.
//!
//! PHP's interface has four implementations; here they are the variants
//! of [`Dependency`], and `instanceof` is a `match`.
//!
//! Upstream: symfony/ux-toolkit src/Dependency/DependencyInterface.php

use std::fmt;

use crate::dependency::importmap_package_dependency::ImportmapPackageDependency;
use crate::dependency::npm_package_dependency::NpmPackageDependency;
use crate::dependency::php_package_dependency::PhpPackageDependency;
use crate::dependency::recipe_dependency::RecipeDependency;

/// `DependencyInterface`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dependency {
    /// `RecipeDependency`.
    Recipe(RecipeDependency),
    /// `PhpPackageDependency`.
    PhpPackage(PhpPackageDependency),
    /// `NpmPackageDependency`.
    NpmPackage(NpmPackageDependency),
    /// `ImportmapPackageDependency`.
    ImportmapPackage(ImportmapPackageDependency),
}

impl Dependency {
    /// `isEquivalentTo()`: the same kind of dependency, on the same
    /// name (whatever the versions).
    pub fn is_equivalent_to(&self, dependency: &Self) -> bool {
        match (self, dependency) {
            (Self::Recipe(a), Self::Recipe(b)) => a.name == b.name,
            (Self::PhpPackage(a), Self::PhpPackage(b)) => a.name == b.name,
            (Self::NpmPackage(a), Self::NpmPackage(b)) => a.name == b.name,
            (Self::ImportmapPackage(a), Self::ImportmapPackage(b)) => a.package == b.package,
            _ => false,
        }
    }

    /// `toDebug()`.
    pub fn to_debug(&self) -> String {
        match self {
            Self::Recipe(d) => d.to_debug(),
            Self::PhpPackage(d) => d.to_debug(),
            Self::NpmPackage(d) => d.to_debug(),
            Self::ImportmapPackage(d) => d.to_debug(),
        }
    }
}

impl fmt::Display for Dependency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Recipe(d) => d.fmt(f),
            Self::PhpPackage(d) => d.fmt(f),
            Self::NpmPackage(d) => d.fmt(f),
            Self::ImportmapPackage(d) => d.fmt(f),
        }
    }
}
