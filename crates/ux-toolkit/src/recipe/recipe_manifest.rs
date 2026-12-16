//! `RecipeManifest`: the `manifest.json` of a recipe.
//!
//! Upstream: symfony/ux-toolkit src/Recipe/RecipeManifest.php

use php_value::Value;
use symfony_filesystem::path::Path;

use crate::assert::Assert;
use crate::dependency::{Dependency, DependencyParser};
use crate::exception::{Error, ErrorClass, Result};
use crate::json_data;
use crate::recipe::RecipeType;

const CONSTRUCT: &str = "Symfony\\UX\\Toolkit\\Recipe\\RecipeManifest::__construct";

/// `final class RecipeManifest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeManifest {
    /// `$type`.
    pub r#type: RecipeType,
    /// `$name`.
    pub name: String,
    /// `$copyFiles`: sources to destinations, in order.
    pub copy_files: Vec<(String, String)>,
    /// `$dependencies`.
    pub dependencies: Vec<Dependency>,
    /// `$versionAdded`.
    pub version_added: Option<String>,
}

impl RecipeManifest {
    /// `new RecipeManifest($type, $name, $copyFiles)`, with no dependency
    /// and no version.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for a copy-files path that is
    /// absolute or escapes its directory.
    pub fn new(
        r#type: RecipeType,
        name: impl Into<String>,
        copy_files: Vec<(String, String)>,
    ) -> Result<Self> {
        Self::with(r#type, name, copy_files, Vec::new(), None)
    }

    /// `new RecipeManifest(...)` with every argument.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with(
        r#type: RecipeType,
        name: impl Into<String>,
        copy_files: Vec<(String, String)>,
        dependencies: Vec<Dependency>,
        version_added: Option<String>,
    ) -> Result<Self> {
        for (source, destination) in &copy_files {
            if !Path::is_relative(source.as_bytes()) {
                return Err(Error::invalid_argument(format!(
                    "Copy file source \"{source}\" must be a relative path."
                )));
            }
            if !Path::is_relative(destination.as_bytes()) {
                return Err(Error::invalid_argument(format!(
                    "Copy file destination \"{destination}\" must be a relative path."
                )));
            }
            Assert::path_does_not_escape_directory(source)?;
            Assert::path_does_not_escape_directory(destination)?;
        }

        Ok(Self {
            r#type,
            name: name.into(),
            copy_files,
            dependencies,
            version_added,
        })
    }

    /// `RecipeManifest::fromJson($json)`.
    ///
    /// # Errors
    ///
    /// A `\JsonException` for malformed JSON, an
    /// `\InvalidArgumentException` for a missing or invalid property.
    pub fn from_json(json: &str) -> Result<Self> {
        let data = json_data::decode(json)?;

        let Some(raw_type) = json_data::get(&data, "type") else {
            return Err(Error::invalid_argument("Property \"type\" is required."));
        };
        let type_name = json_data::string_argument(
            raw_type,
            "Symfony\\UX\\Toolkit\\Recipe\\RecipeType::tryFrom",
            1,
            "value",
        )?;
        let Some(r#type) = RecipeType::try_from_value(&type_name) else {
            let valid = RecipeType::CASES.map(RecipeType::value).join("\", \"");
            return Err(Error::invalid_argument(format!(
                "The recipe type \"{type_name}\" is not supported, valid types are \"{valid}\"."
            )));
        };

        let dependencies = json_data::optional_array_argument(
            json_data::get(&data, "dependencies"),
            "Symfony\\UX\\Toolkit\\Dependency\\DependencyParser::parse",
            1,
            "dependencies",
        )?;
        let dependencies = DependencyParser::parse(dependencies, true)?;

        let version_added = match json_data::get(&data, "version-added") {
            None => None,
            Some(Value::String(version)) if !version.as_bytes().is_empty() => {
                Some(version.to_string_lossy().into_owned())
            }
            Some(_) => {
                return Err(Error::invalid_argument(
                    "The \"version-added\" property must be a non-empty string.",
                ));
            }
        };

        let Some(name) = json_data::get(&data, "name") else {
            return Err(Error::invalid_argument("Property \"name\" is required."));
        };
        let copy_files = json_data::get(&data, "copy-files");
        let name = json_data::string_argument(name, CONSTRUCT, 2, "name")?;

        let copy_files = match copy_files {
            None => Vec::new(),
            Some(value) => {
                let array = json_data::array_argument(value, CONSTRUCT, 3, "copyFiles")?;
                array
                    .iter()
                    .map(|(source, destination)| {
                        let destination = destination.to_php_string().ok_or_else(|| {
                            Error::new(
                                ErrorClass::Type,
                                format!(
                                    "Symfony\\Component\\Filesystem\\Path::isRelative(): Argument #1 ($path) must be of type string, {} given",
                                    destination.debug_type()
                                ),
                            )
                        })?;
                        Ok((
                            json_data::key_string(source),
                            destination.to_string_lossy().into_owned(),
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?
            }
        };

        Self::with(r#type, name, copy_files, dependencies, version_added)
    }
}
