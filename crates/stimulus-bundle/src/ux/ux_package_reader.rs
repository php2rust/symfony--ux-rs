//! Port of `Symfony\UX\StimulusBundle\Ux\UxPackageReader` (internal):
//! reads the `symfony` configuration of a UX package's `package.json`.
//!
//! PHP asks Composer's `InstalledVersions` for the install path of the
//! package first. A Rust application has no Composer install, so the
//! package is looked for where Composer puts it without a custom
//! installer: `<projectDir>/vendor/<package>`, PHP's fallback.
//!
//! Upstream: symfony/stimulus-bundle src/Ux/UxPackageReader.php

use std::path::{Path, PathBuf};
use std::{error, fmt, fs};

use php_value::json::decode_assoc;
use php_value::{Key, PhpArray, Value};

use crate::ux::ux_package_metadata::UxPackageMetadata;

/// `json_decode()`'s default depth.
const JSON_DEPTH: usize = 512;

/// A `\RuntimeException` of the reader, or the `TypeError` of a
/// `symfony` key that is not an array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: &'static str,
    message: String,
}

impl Error {
    const fn runtime(message: String) -> Self {
        Self {
            class: "RuntimeException",
            message,
        }
    }

    /// The PHP exception class.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        self.class
    }

    /// The PHP exception message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class, self.message)
    }
}

impl error::Error for Error {}

/// `UxPackageReader`.
#[derive(Debug, Clone)]
pub struct UxPackageReader {
    project_dir: PathBuf,
}

impl UxPackageReader {
    /// `new UxPackageReader($projectDir)`.
    pub fn new(project_dir: impl Into<PathBuf>) -> Self {
        Self {
            project_dir: project_dir.into(),
        }
    }

    /// `readPackageMetadata($packageName)`.
    ///
    /// # Errors
    ///
    /// Upstream's `\RuntimeException` when the package directory or its
    /// `package.json` is not found, and PHP's errors when the file cannot
    /// be read or its `symfony` key is not an array.
    pub fn read_package_metadata(&self, package_name: &str) -> Result<UxPackageMetadata, Error> {
        // remove the '@' from the name to get back to the PHP package name
        let php_package_name = package_name.get(1..).unwrap_or_default();
        let php_package_path = self.project_dir.join("vendor").join(php_package_name);

        if !php_package_path.is_dir() {
            return Err(Error::runtime(format!(
                "Could not find package \"{php_package_name}\" referred to from controllers.json."
            )));
        }
        let mut package_config_json_path = php_package_path.join("assets/package.json");
        if !package_config_json_path.exists() {
            package_config_json_path = php_package_path.join("Resources/assets/package.json");
        }
        if !package_config_json_path.exists() {
            return Err(Error::runtime(format!(
                "Could not find package.json in the \"{}\" package.",
                php_package_path.display()
            )));
        }

        let package_config_json = fs::read(&package_config_json_path).map_err(|e| Error {
            class: "ErrorException",
            message: format!(
                "file_get_contents({}): Failed to open stream: {e}",
                package_config_json_path.display()
            ),
        })?;
        // json_decode() without JSON_THROW_ON_ERROR: invalid JSON is null
        let package_config_data =
            decode_assoc(&package_config_json, JSON_DEPTH, false).unwrap_or(Value::Null);

        Ok(UxPackageMetadata {
            package_directory: package_config_json_path
                .parent()
                .map_or_else(PathBuf::new, Path::to_path_buf),
            symfony_config: symfony_config(&package_config_data)?,
            package_name: php_package_name.to_owned(),
        })
    }
}

/// `$packageConfigData['symfony'] ?? []`, passed to an `array` parameter.
fn symfony_config(data: &Value) -> Result<PhpArray, Error> {
    let config = match data {
        Value::Array(array) => array.get(&Key::from("symfony")).cloned(),
        _ => None,
    };
    match config {
        None | Some(Value::Null) => Ok(PhpArray::new()),
        Some(Value::Array(array)) => Ok(array),
        Some(other) => Err(Error {
            class: "TypeError",
            message: format!(
                "Symfony\\UX\\StimulusBundle\\Ux\\UxPackageMetadata::__construct(): Argument #2 ($symfonyConfig) must be of type array, {} given",
                other.debug_type()
            ),
        }),
    }
}
