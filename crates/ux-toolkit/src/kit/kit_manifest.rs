//! `KitManifest`: the `manifest.json` of a kit.
//!
//! Upstream: symfony/ux-toolkit src/Kit/KitManifest.php

use crate::assert::Assert;
use crate::dependency::{Dependency, DependencyParser};
use crate::exception::{Error, Result};
use crate::json_data;
use crate::php::filter_validate_url;

const CONSTRUCT: &str = "Symfony\\UX\\Toolkit\\Kit\\KitManifest::__construct";

/// `final class KitManifest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitManifest {
    /// `$name`.
    pub name: String,
    /// `$description`.
    pub description: String,
    /// `$license`.
    pub license: String,
    /// `$homepage`.
    pub homepage: String,
    /// `$installAsMarkdown`.
    pub install_as_markdown: Option<String>,
    /// `$dependencies`: kit-global dependencies, available to every recipe.
    pub dependencies: Vec<Dependency>,
    /// `$color`: the accent color of the kit, used when rendering its
    /// documentation.
    pub color: Option<String>,
    /// `$icon`: the path, relative to the kit root, to an SVG icon of the
    /// kit.
    pub icon: Option<String>,
    /// `$copyFiles`: kit-global files (e.g. fonts), installed with every
    /// recipe; sources to destinations, in order.
    pub copy_files: Vec<(String, String)>,
}

impl KitManifest {
    /// `new KitManifest($name, $description, $license, $homepage)`, with
    /// no dependency, color, icon or file.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for an invalid kit name, homepage URL
    /// or copy-files entry.
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        license: impl Into<String>,
        homepage: impl Into<String>,
    ) -> Result<Self> {
        Self::with(
            name.into(),
            description.into(),
            license.into(),
            homepage.into(),
            Vec::new(),
            None,
            None,
            Vec::new(),
        )
    }

    /// `new KitManifest(...)` with every argument but `installAsMarkdown`.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    #[expect(clippy::too_many_arguments, reason = "one per manifest property")]
    pub fn with(
        name: String,
        description: String,
        license: String,
        homepage: String,
        dependencies: Vec<Dependency>,
        color: Option<String>,
        icon: Option<String>,
        copy_files: Vec<(String, String)>,
    ) -> Result<Self> {
        Assert::kit_name(&name)?;
        Assert::copy_files(&copy_files)?;
        if !filter_validate_url(&homepage) {
            return Err(Error::invalid_argument(format!(
                "Invalid homepage URL \"{homepage}\"."
            )));
        }
        Ok(Self {
            name,
            description,
            license,
            homepage,
            install_as_markdown: None,
            dependencies,
            color,
            icon,
            copy_files,
        })
    }

    /// `KitManifest::fromJson($json)`.
    ///
    /// # Errors
    ///
    /// A `\JsonException` for malformed JSON, an
    /// `\InvalidArgumentException` for a missing or invalid property.
    pub fn from_json(json: &str) -> Result<Self> {
        let data = json_data::decode(json)?;
        // The arguments are all evaluated (a missing property throws) before
        // the constructor coerces them.
        let required = |key: &str| {
            json_data::get(&data, key)
                .ok_or_else(|| Error::invalid_argument(format!("Property \"{key}\" is required.")))
        };
        let name = required("name")?;
        let description = required("description")?;
        let license = required("license")?;
        let homepage = required("homepage")?;
        let dependencies = json_data::optional_array_argument(
            json_data::get(&data, "dependencies"),
            "Symfony\\UX\\Toolkit\\Dependency\\DependencyParser::parse",
            1,
            "dependencies",
        )?;
        let dependencies = DependencyParser::parse(dependencies, false)?;
        let color = json_data::get(&data, "color");
        let icon = json_data::get(&data, "icon");

        let name = json_data::string_argument(name, CONSTRUCT, 1, "name")?;
        let description = json_data::string_argument(description, CONSTRUCT, 2, "description")?;
        let license = json_data::string_argument(license, CONSTRUCT, 3, "license")?;
        let homepage = json_data::string_argument(homepage, CONSTRUCT, 4, "homepage")?;
        let color = color
            .map(|value| json_data::string_argument(value, CONSTRUCT, 7, "color"))
            .transpose()?;
        let icon = icon
            .map(|value| json_data::string_argument(value, CONSTRUCT, 8, "icon"))
            .transpose()?;

        let copy_files =
            json_data::copy_files_argument(json_data::get(&data, "copy-files"), CONSTRUCT, 9)?;

        Self::with(
            name,
            description,
            license,
            homepage,
            dependencies,
            color,
            icon,
            copy_files,
        )
    }
}
