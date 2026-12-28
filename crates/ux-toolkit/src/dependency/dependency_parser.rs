//! `DependencyParser`: reads the `dependencies` object of a kit or a
//! recipe manifest.
//!
//! Upstream: symfony/ux-toolkit src/Dependency/DependencyParser.php

use php_value::ops::to_int;
use php_value::{Key, PhpArray, Value};

use crate::dependency::constraint_version::ConstraintVersion;
use crate::dependency::dependency_interface::Dependency;
use crate::dependency::importmap_package_dependency::ImportmapPackageDependency;
use crate::dependency::npm_package_dependency::NpmPackageDependency;
use crate::dependency::php_package_dependency::PhpPackageDependency;
use crate::dependency::recipe_dependency::RecipeDependency;
use crate::exception::{Error, Result};

/// `final class DependencyParser`.
#[derive(Debug, Clone, Copy)]
pub struct DependencyParser;

/// `%d` of an array key.
fn index(key: &Key) -> i64 {
    match key {
        Key::Int(i) => *i,
        Key::Str(s) => to_int(&Value::String(s.clone())),
    }
}

/// `foreach ($dependencies[$type] ?? [] as $i => $name)`, each value a
/// non-empty string.
fn names(dependencies: &PhpArray, kind: &str) -> Result<Vec<String>> {
    let Some(Value::Array(list)) = dependencies.get(&Key::from(kind)) else {
        return Ok(Vec::new());
    };
    let mut names = Vec::new();
    for (i, value) in list.iter() {
        match value {
            Value::String(name) if !name.as_bytes().is_empty() => {
                names.push(String::from_utf8_lossy(name.as_bytes()).into_owned());
            }
            _ => {
                return Err(Error::invalid_argument(format!(
                    "The dependency #{} of type \"{kind}\" must be a non-empty string.",
                    index(i)
                )));
            }
        }
    }
    Ok(names)
}

/// `splitVersion($package)`: splits "package@version", "@scope/package" or
/// "@scope/package@version" into its name and its version.
fn split_version(package: &str) -> Result<(&str, Option<ConstraintVersion>)> {
    match package.rfind('@').filter(|position| *position != 0) {
        Some(position) => Ok((
            &package[..position],
            Some(ConstraintVersion::new(&package[position + 1..])?),
        )),
        None => Ok((package, None)),
    }
}

impl DependencyParser {
    /// `parse($dependencies, $allowRecipe)`: `dependencies` is the raw
    /// `dependencies` object, or `None` when absent; `allow_recipe` is
    /// whether the `recipe` dependency type is allowed (recipes only).
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for a malformed object.
    pub fn parse(dependencies: Option<&PhpArray>, allow_recipe: bool) -> Result<Vec<Dependency>> {
        let Some(dependencies) = dependencies else {
            return Ok(Vec::new());
        };
        if !dependencies.is_empty() && dependencies.is_list() {
            return Err(Error::invalid_argument(
                "The \"dependencies\" property must be an object.",
            ));
        }
        let mut rest = dependencies.clone();

        let mut parsed = Vec::new();
        if allow_recipe {
            for name in names(dependencies, "recipe")? {
                parsed.push(Dependency::Recipe(RecipeDependency::new(name)));
            }
            rest.remove(&Key::from("recipe"));
        }

        for package in names(dependencies, "composer")? {
            // format: "package:version"
            let dependency = match package.split_once(':') {
                Some((name, version)) => {
                    PhpPackageDependency::new(name, Some(ConstraintVersion::new(version)?))?
                }
                None => PhpPackageDependency::new(package, None)?,
            };
            parsed.push(Dependency::PhpPackage(dependency));
        }

        for package in names(dependencies, "npm")? {
            let (name, version) = split_version(&package)?;
            parsed.push(Dependency::NpmPackage(NpmPackageDependency::new(
                name, version,
            )?));
        }

        for package in names(dependencies, "importmap")? {
            let (name, version) = split_version(&package)?;
            parsed.push(Dependency::ImportmapPackage(
                ImportmapPackageDependency::new(name, version)?,
            ));
        }

        for kind in ["composer", "npm", "importmap"] {
            rest.remove(&Key::from(kind));
        }
        if !rest.is_empty() {
            let kinds: Vec<String> = rest
                .keys()
                .map(|key| match key {
                    Key::Int(i) => i.to_string(),
                    Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                })
                .collect();
            return Err(Error::invalid_argument(format!(
                "The dependency types \"{}\" are not supported.",
                kinds.join("\", \"")
            )));
        }

        Ok(parsed)
    }
}
