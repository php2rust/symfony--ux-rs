//! The `Symfony\UX\StimulusBundle\AssetMapper` namespace: the Stimulus
//! controllers found for symfony/asset-mapper and the compiler that
//! writes them into the bundle's `loader.js`.
//!
//! Upstream: none

pub mod auto_import_locator;
pub mod controllers_map_generator;
pub mod mapped_controller_asset;
pub mod mapped_controller_auto_import;
pub mod stimulus_loader_java_script_compiler;

use std::{error, fmt, result};

use symfony_asset_mapper::Class;

use crate::ux::ux_package_reader;

/// An exception thrown by this namespace, or one it lets through.
#[derive(Debug, Clone)]
pub enum Error {
    /// A PHP exception thrown here (`\LogicException`,
    /// `\RuntimeException`, `\InvalidArgumentException`, `\JsonException`).
    Thrown {
        /// The PHP class.
        class: Class,
        /// The message.
        message: String,
    },
    /// An exception of the asset mapper.
    AssetMapper(symfony_asset_mapper::Error),
    /// An exception of `UxPackageReader::readPackageMetadata()`.
    Ux(ux_package_reader::Error),
    /// An exception of Finder.
    Finder(symfony_finder::Error),
}

/// The result of a call that may throw.
pub type Result<T, E = Error> = result::Result<T, E>;

impl Error {
    pub(crate) const fn logic(message: String) -> Self {
        Self::Thrown {
            class: Class::PhpLogic,
            message,
        }
    }

    pub(crate) const fn runtime(message: String) -> Self {
        Self::Thrown {
            class: Class::PhpRuntime,
            message,
        }
    }

    /// The PHP exception class.
    #[must_use]
    pub fn class(&self) -> &'static str {
        match self {
            Self::Thrown { class, .. } => class.name(),
            Self::AssetMapper(e) => e.class().name(),
            Self::Ux(e) => e.class(),
            Self::Finder(e) => e.class(),
        }
    }

    /// The PHP exception message.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Thrown { message, .. } => message.clone(),
            Self::AssetMapper(e) => e.message_lossy(),
            Self::Ux(e) => e.message().to_owned(),
            Self::Finder(e) => e.to_string(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl error::Error for Error {}

impl From<symfony_asset_mapper::Error> for Error {
    fn from(e: symfony_asset_mapper::Error) -> Self {
        Self::AssetMapper(e)
    }
}

impl From<ux_package_reader::Error> for Error {
    fn from(e: ux_package_reader::Error) -> Self {
        Self::Ux(e)
    }
}

impl From<symfony_finder::Error> for Error {
    fn from(e: symfony_finder::Error) -> Self {
        Self::Finder(e)
    }
}

impl From<symfony_filesystem::Error> for Error {
    fn from(e: symfony_filesystem::Error) -> Self {
        Self::AssetMapper(e.into())
    }
}

/// The exception as the asset mapper's compilers throw it, for
/// `StimulusLoaderJavaScriptCompiler::compile()`.
impl From<Error> for symfony_asset_mapper::Error {
    fn from(e: Error) -> Self {
        match e {
            Error::Thrown { class, message } => Self::new(class, message),
            Error::AssetMapper(e) => e,
            Error::Ux(e) => {
                let class = if e.class() == "TypeError" {
                    Class::PhpError
                } else {
                    Class::PhpRuntime
                };
                Self::new(class, e.message())
            }
            Error::Finder(e) => {
                let class = if e.is_instance_of("InvalidArgumentException") {
                    Class::InvalidArgument
                } else if e.is_instance_of("LogicException") {
                    Class::PhpLogic
                } else {
                    Class::PhpRuntime
                };
                Self::new(class, e.to_string())
            }
        }
    }
}
