//! Port of `Symfony\UX\Icons\Registry\LocalSvgIconRegistry` (internal):
//! icons read from SVG files under a directory, or under the directory of
//! an icon set's prefix.
//!
//! The files of a bundle inside the program (`vendor://`, [`symfony_finder::embedded`]) count too.
//!
//! Upstream: symfony/ux-icons src/Registry/LocalSvgIconRegistry.php

use std::path::Path;

use symfony_filesystem::{Error as FilesystemError, Filesystem};
use symfony_finder::fs;

use crate::exception::{Error, IconNotFoundException};
use crate::icon::Icon;
use crate::icon_factory::IconFactory;
use crate::icon_registry_interface::IconRegistryInterface;

/// `LocalSvgIconRegistry`.
#[derive(Debug, Clone)]
pub struct LocalSvgIconRegistry {
    /// `$iconFactory`.
    factory: IconFactory,
    /// `$iconDir`.
    dir: String,
    /// `$iconSetPaths`: (prefix, directory), in the array's order.
    set_paths: Vec<(String, String)>,
}

impl LocalSvgIconRegistry {
    /// `new LocalSvgIconRegistry($iconFactory, $iconDir, $iconSetPaths)`.
    #[must_use]
    pub fn new(
        icon_factory: IconFactory,
        icon_dir: impl Into<String>,
        icon_set_paths: Vec<(String, String)>,
    ) -> Self {
        Self {
            factory: icon_factory,
            dir: icon_dir.into(),
            set_paths: icon_set_paths,
        }
    }

    /// `has($name)`.
    ///
    /// # Errors
    ///
    /// What reading the icon file throws, other than
    /// `IconNotFoundException`.
    pub fn has(&self, name: &str) -> Result<bool, Error> {
        match self.get(name) {
            Ok(_) => Ok(true),
            Err(Error::IconNotFound(_)) => Ok(false),
            Err(other) => Err(other),
        }
    }

    /// `add($name, $svg)`: writes `<iconDir>/<name>.svg`.
    ///
    /// # Errors
    ///
    /// symfony/filesystem's `IOException` when the file cannot be
    /// written.
    pub fn add(&self, name: &str, svg: &str) -> Result<(), FilesystemError> {
        let filename = format!("{}/{name}.svg", self.dir);

        Filesystem::new().dump_file(filename.as_bytes(), svg.as_bytes())
    }

    /// `$this->iconSetPaths[$prefix] ?? null`, when truthy.
    fn icon_set_path(&self, prefix: &str) -> Option<&str> {
        self.set_paths
            .iter()
            .find(|(p, _)| p == prefix)
            .map(|(_, path)| path.as_str())
            .filter(|path| !path.is_empty() && *path != "0")
    }
}

impl IconRegistryInterface for LocalSvgIconRegistry {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        if let Some((prefix, icon)) = name.split_once(':') {
            if prefix.is_empty() || icon.is_empty() {
                return Err(IconNotFoundException::new(format!(
                    "The icon name \"{name}\" is not valid."
                ))
                .into());
            }
            if let Some(prefix_path) = self.icon_set_path(prefix) {
                let filename = format!("{prefix_path}/{}.svg", icon.replace(':', "/"));
                if !fs::file_exists(filename.as_bytes()) {
                    return Err(IconNotFoundException::new(format!(
                        "The icon \"{name}\" ({filename}) does not exist."
                    ))
                    .into());
                }
                return self.factory.from_file(Path::new(&filename));
            }
        }
        let filepath = format!("{}.svg", name.replace(':', "/"));
        let filename = format!("{}/{filepath}", self.dir);
        if fs::file_exists(filename.as_bytes()) {
            return self.factory.from_file(Path::new(&filename));
        }
        Err(
            IconNotFoundException::new(format!("The icon \"{name}\" ({filename}) does not exist."))
                .into(),
        )
    }
}
