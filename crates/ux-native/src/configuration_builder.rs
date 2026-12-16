//! Port of `Symfony\UX\Native\ConfigurationBuilder`: the configurations
//! by URL path, and the JSON files `build()` writes for them.
//!
//! The configurations are shared ([`Arc`]): `get()` returns the object
//! `add()` was given, as PHP does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/ConfigurationBuilder.php

#![expect(
    clippy::disallowed_types,
    reason = "a configuration is shared between the builder and its callers, as PHP shares objects"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::Value;
use php_value::json::{
    EncodeFailure, JSON_PRETTY_PRINT, JSON_THROW_ON_ERROR, JSON_UNESCAPED_SLASHES,
    JSON_UNESCAPED_UNICODE, encode,
};
use symfony_filesystem::Filesystem;
use symfony_http_foundation::exception::{
    Class as HttpFoundationClass, Error as HttpFoundationError,
};

use crate::configuration::Configuration;
use crate::error::Error;

/// `ConfigurationBuilder::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\ConfigurationBuilder";

/// `final class ConfigurationBuilder`.
#[derive(Debug)]
pub struct ConfigurationBuilder {
    /// `array<string, Configuration> $configs`, in the order they were
    /// added.
    configs: Mutex<Vec<(String, Arc<Configuration>)>>,
    output_dir: String,
}

impl ConfigurationBuilder {
    /// `new ConfigurationBuilder($outputDir)`.
    #[must_use]
    pub fn new(output_dir: impl Into<String>) -> Self {
        Self {
            configs: Mutex::new(Vec::new()),
            output_dir: output_dir.into(),
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the list is replaced or pushed whole, so a poisoned lock holds whole values"
    )]
    fn configs(&self) -> MutexGuard<'_, Vec<(String, Arc<Configuration>)>> {
        self.configs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `add($url, $configuration)`: the configuration of `url`, in place
    /// of the one it had.
    pub fn add(&self, url: &str, configuration: Arc<Configuration>) {
        let mut configs = self.configs();
        if let Some(entry) = configs.iter_mut().find(|(path, _)| path == url) {
            entry.1 = configuration;
        } else {
            configs.push((url.to_owned(), configuration));
        }
    }

    /// `has($url)`.
    #[must_use]
    pub fn has(&self, url: &str) -> bool {
        self.configs().iter().any(|(path, _)| path == url)
    }

    /// `get($pathInfo)`.
    ///
    /// # Errors
    ///
    /// `FileNotFoundException` when `path_info` has no configuration.
    /// Its constructor takes a path: the message is `The file "...
    /// " does not exist` around the one upstream gives.
    pub fn get(&self, path_info: &str) -> Result<Arc<Configuration>, Error> {
        self.configs()
            .iter()
            .find(|(path, _)| path == path_info)
            .map(|(_, configuration)| Arc::clone(configuration))
            .ok_or_else(|| {
                let path = format!("Configuration not found for path: \"{path_info}\".");
                Error::from(HttpFoundationError::new(
                    HttpFoundationClass::FileNotFound,
                    format!("The file \"{path}\" does not exist"),
                ))
            })
    }

    /// `build()`: writes each configuration, JSON-encoded, to its URL
    /// path under the output directory.
    ///
    /// # Errors
    ///
    /// `\JsonException` when a configuration cannot be encoded, and the
    /// filesystem's `IOException` when a file cannot be written.
    pub fn build(&self) -> Result<(), Error> {
        let filesystem = Filesystem::new();
        let configs = self.configs().clone();
        for (url, configuration) in configs {
            let path = format!(
                "{}/{}",
                self.output_dir.trim_end_matches('/'),
                url.trim_start_matches('/')
            );
            filesystem.dump_file(path.as_bytes(), Self::encode(&configuration)?.as_bytes())?;
        }
        Ok(())
    }

    /// `encode($configuration)`: `json_encode()` of `toArray()`, with
    /// `JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE |
    /// JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT`.
    fn encode(configuration: &Configuration) -> Result<String, Error> {
        match encode(
            &Value::Array(configuration.to_array()),
            JSON_UNESCAPED_SLASHES
                | JSON_UNESCAPED_UNICODE
                | JSON_THROW_ON_ERROR
                | JSON_PRETTY_PRINT,
            512,
        ) {
            Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
            Err(EncodeFailure::Json { error, .. }) => {
                Err(Error::new("JsonException", error.to_string()))
            }
            Err(EncodeFailure::Thrown(thrown)) => Err(thrown.into()),
        }
    }
}
