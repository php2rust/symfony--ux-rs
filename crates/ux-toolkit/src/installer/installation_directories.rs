//! `InstallationDirectories`: where the components and the Stimulus
//! controllers of recipes are installed.
//!
//! Upstream: symfony/ux-toolkit src/Installer/InstallationDirectories.php

use symfony_filesystem::Path;

use crate::assert::Assert;
use crate::exception::{Error, Result};
use crate::recipe::recipe::join;
use crate::regex;

/// `final class InstallationDirectories`: the directories where recipes
/// install their files, which the `%COMPONENTS_DIR%` and
/// `%CONTROLLERS_DIR%` placeholders in the destinations of their
/// `copy-files` name.
///
/// Components and controllers installed in a subdirectory get it as a
/// prefix of their names, as `TwigComponent` and the Stimulus loaders
/// derive these names from the path of the files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallationDirectories {
    components_dir: String,
    components_subdirectory: Option<String>,
    controllers_dir: String,
    controllers_subdirectory: Option<String>,
}

impl Default for InstallationDirectories {
    /// `new InstallationDirectories()`.
    fn default() -> Self {
        Self {
            components_dir: Self::DEFAULT_COMPONENTS_DIR.to_owned(),
            components_subdirectory: None,
            controllers_dir: Self::DEFAULT_CONTROLLERS_DIR.to_owned(),
            controllers_subdirectory: None,
        }
    }
}

impl InstallationDirectories {
    /// `DEFAULT_COMPONENTS_DIR`.
    pub const DEFAULT_COMPONENTS_DIR: &'static str = "templates/components";
    /// `DEFAULT_CONTROLLERS_DIR`.
    pub const DEFAULT_CONTROLLERS_DIR: &'static str = "assets/controllers";

    /// `COMPONENTS_DIR_PLACEHOLDER`.
    pub const COMPONENTS_DIR_PLACEHOLDER: &'static str = "%COMPONENTS_DIR%";
    /// `CONTROLLERS_DIR_PLACEHOLDER`.
    pub const CONTROLLERS_DIR_PLACEHOLDER: &'static str = "%CONTROLLERS_DIR%";

    /// `new InstallationDirectories($componentsDir, $componentsSubdirectory,
    /// $controllersDir, $controllersSubdirectory)`.
    ///
    /// # Errors
    ///
    /// The errors of [`Self::normalize_directory`] and
    /// [`Self::normalize_subdirectory`].
    pub fn new(
        components_dir: &str,
        components_subdirectory: Option<&str>,
        controllers_dir: &str,
        controllers_subdirectory: Option<&str>,
    ) -> Result<Self> {
        Ok(Self {
            components_dir: Self::normalize_directory(components_dir)?,
            components_subdirectory: components_subdirectory
                .map(Self::normalize_subdirectory)
                .transpose()?,
            controllers_dir: Self::normalize_directory(controllers_dir)?,
            controllers_subdirectory: controllers_subdirectory
                .map(Self::normalize_subdirectory)
                .transpose()?,
        })
    }

    /// `assertKnownPlaceholders($path)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the path contains an unknown
    /// placeholder.
    pub fn assert_known_placeholders(path: &str) -> Result<()> {
        for found in regex::all("/%[A-Z_]+%/", path) {
            let placeholder = found.get(0);
            if ![
                Self::COMPONENTS_DIR_PLACEHOLDER,
                Self::CONTROLLERS_DIR_PLACEHOLDER,
            ]
            .contains(&placeholder)
            {
                return Err(Error::invalid_argument(format!(
                    "Unknown placeholder \"{placeholder}\" in \"{path}\", supported placeholders are \"{}\", \"{}\".",
                    Self::COMPONENTS_DIR_PLACEHOLDER,
                    Self::CONTROLLERS_DIR_PLACEHOLDER
                )));
            }
        }
        Ok(())
    }

    /// `resolve($path)`: the path with its placeholders replaced.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the path contains an unknown
    /// placeholder.
    pub fn resolve(&self, path: &str) -> Result<String> {
        Self::assert_known_placeholders(path)?;

        let components = join(&[
            &self.components_dir,
            self.components_subdirectory.as_deref().unwrap_or_default(),
        ])?;
        let controllers = join(&[
            &self.controllers_dir,
            self.controllers_subdirectory.as_deref().unwrap_or_default(),
        ])?;

        // strtr(): what replaced a placeholder is not read again
        Ok(regex::replace_callback(
            "/%(?:COMPONENTS|CONTROLLERS)_DIR%/",
            path,
            |found| {
                if found.get(0) == Self::COMPONENTS_DIR_PLACEHOLDER {
                    components.clone()
                } else {
                    controllers.clone()
                }
            },
        ))
    }

    /// `getComponentNamePrefix()`: the prefix `TwigComponent` adds to the
    /// name of an anonymous component installed in the components
    /// subdirectory (e.g. "ui:" for "ui").
    pub fn get_component_name_prefix(&self) -> String {
        self.components_subdirectory
            .as_ref()
            .map_or_else(String::new, |subdirectory| {
                format!("{}:", subdirectory.replace('/', ":"))
            })
    }

    /// `getStimulusIdentifierPrefix()`: the prefix Stimulus loaders add to
    /// the identifier of a controller installed in the controllers
    /// subdirectory (e.g. "ui--" for "ui").
    pub fn get_stimulus_identifier_prefix(&self) -> String {
        self.controllers_subdirectory
            .as_ref()
            .map_or_else(String::new, |subdirectory| {
                format!("{}--", subdirectory.replace('_', "-").replace('/', "--"))
            })
    }

    /// `normalizeDirectory($directory)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the directory is not a relative
    /// path to a directory inside the project.
    pub fn normalize_directory(directory: &str) -> Result<String> {
        if directory.is_empty() {
            return Err(Error::invalid_argument("The directory must not be empty."));
        }
        if directory.contains('\0') {
            return Err(Error::invalid_argument(
                "The directory must not contain a null byte.",
            ));
        }
        // Path::isRelative() accepts "C:\" and "\\server" outside of Windows, where the same configuration may be used
        if !Path::is_relative(directory.as_bytes())
            || regex::is_match("/^(?:[\\/\\\\]|[a-z][a-z0-9+.-]*:)/i", directory)
        {
            return Err(Error::invalid_argument(format!(
                "The directory \"{directory}\" must be a relative path."
            )));
        }

        Assert::path_does_not_escape_directory(directory)?;

        let canonical_directory =
            Path::canonicalize(directory.as_bytes()).map_err(|e| Error::filesystem(&e))?;
        if canonical_directory.is_empty() {
            return Err(Error::invalid_argument(format!(
                "The directory \"{directory}\" must be inside the project."
            )));
        }

        Ok(String::from_utf8_lossy(&canonical_directory).into_owned())
    }

    /// `normalizeSubdirectory($subdirectory)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the subdirectory contains anything
    /// else than directory names.
    pub fn normalize_subdirectory(subdirectory: &str) -> Result<String> {
        // its path ends up in component names and Stimulus identifiers
        if !regex::is_match("/^[\\w-]+(?:\\/[\\w-]+)*\\/?$/D", subdirectory) {
            return Err(Error::invalid_argument(format!(
                "The subdirectory \"{subdirectory}\" must only contain letters, digits, \"_\" and \"-\", with \"/\" between directories."
            )));
        }

        Ok(subdirectory.trim_end_matches('/').to_owned())
    }
}
