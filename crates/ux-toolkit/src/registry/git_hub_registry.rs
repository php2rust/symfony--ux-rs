//! `GitHubRegistry`: a kit downloaded from a GitHub repository.
//!
//! Upstream streams the archive into a file; here the response body is
//! read whole and written once.
//!
//! Upstream: symfony/ux-toolkit src/Registry/GitHubRegistry.php

#![expect(
    clippy::disallowed_types,
    reason = "the HTTP client is shared as an Arc<dyn HttpClientInterface>"
)]

use std::any::Any;
use std::sync::Arc;
use std::{env, fmt, fs};

use php_value::PhpArray;
use symfony_filesystem::Filesystem;
use symfony_finder::Finder;
use symfony_http_client::{HttpClient, HttpClientInterface};
use zip::ZipArchive;

use crate::exception::{Error, Result};
use crate::kit::{Kit, KitFactory};
use crate::recipe::recipe::join;
use crate::regex;
use crate::registry::{GitHubRegistryIdentity, RE_GITHUB_KIT, RegistryInterface};

/// `final class GitHubRegistry implements RegistryInterface`.
pub struct GitHubRegistry {
    kit_factory: KitFactory,
    filesystem: Filesystem,
    http_client: Arc<dyn HttpClientInterface>,
}

impl fmt::Debug for GitHubRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GitHubRegistry").finish_non_exhaustive()
    }
}

impl GitHubRegistry {
    /// `new GitHubRegistry($kitFactory, $filesystem, $httpClient)`;
    /// without a client, `HttpClient::create()`.
    ///
    /// # Errors
    ///
    /// The errors of `HttpClient::create()`.
    pub fn new(
        kit_factory: KitFactory,
        filesystem: Filesystem,
        http_client: Option<Arc<dyn HttpClientInterface>>,
    ) -> Result<Self> {
        let http_client = match http_client {
            Some(http_client) => http_client,
            None => Arc::new(
                HttpClient::create(PhpArray::new(), 6, 50)
                    .map_err(|e| Error::runtime(e.to_string()))?,
            ),
        };
        Ok(Self {
            kit_factory,
            filesystem,
            http_client,
        })
    }

    /// `supports($kitName)`.
    pub fn supports(kit_name: &str) -> bool {
        regex::is_match(RE_GITHUB_KIT, kit_name)
    }

    fn download_repository(&self, identity: &GitHubRegistryIdentity) -> Result<String> {
        let zip_url = format!(
            "https://github.com/{}/{}/archive/{}.zip",
            identity.author_name, identity.repository_name, identity.version,
        );

        let tmp_dir = self.create_tmp_dir()?;
        let archive_path = join(&[&tmp_dir, "archive.zip"])?;

        // Download the archive
        let http = |e: symfony_http_client::Exception| Error::runtime(e.to_string());
        let response = self
            .http_client
            .request("GET", zip_url.as_bytes(), PhpArray::new())
            .map_err(http)?;
        if response.get_status_code().map_err(http)? != 200 {
            return Err(Error::runtime(format!(
                "Unable to download the archive from \"{zip_url}\", ensure the repository exists and the version is valid."
            )));
        }
        let content = response.get_content(true).map_err(http)?;
        fs::write(&archive_path, content.as_bytes()).map_err(|e| Error::runtime(e.to_string()))?;

        // Extract the archive
        let file = fs::File::open(&archive_path).map_err(|e| Error::runtime(e.to_string()))?;
        ZipArchive::new(file)
            .and_then(|mut zip| zip.extract(&tmp_dir))
            .map_err(|e| Error::runtime(e.to_string()))?;

        // GitHub picks the root directory name: tag "v1.0.0" -> "repo-1.0.0", short SHA -> full SHA
        let mut finder = Finder::new();
        finder
            .directories()
            .r#in(tmp_dir.as_str())
            .map_err(|e| Error::finder(&e))?
            .depth("== 0")
            .map_err(|e| Error::finder(&e))?;
        let mut root_dirs = Vec::new();
        for dir in finder.get_iterator().map_err(|e| Error::finder(&e))? {
            let dir = dir.map_err(|e| Error::finder(&e))?;
            root_dirs.push(String::from_utf8_lossy(dir.get_pathname()).into_owned());
        }
        match <[String; 1]>::try_from(root_dirs) {
            Ok([root_dir]) => Ok(root_dir),
            Err(_) => Err(Error::runtime(format!(
                "Unable to extract the archive from \"{zip_url}\", ensure the repository exists and the version is valid."
            ))),
        }
    }

    fn create_tmp_dir(&self) -> Result<String> {
        let fs_error = |e: symfony_filesystem::Error| Error::filesystem(&e);
        let temp_dir = env::temp_dir();
        let dir = self
            .filesystem
            .tempnam(temp_dir.to_string_lossy().as_bytes(), b"ux_toolkit_github_")
            .map_err(fs_error)?;
        self.filesystem.remove(&[&dir]).map_err(fs_error)?;
        self.filesystem.mkdir(&dir, 0o777).map_err(fs_error)?;

        Ok(String::from_utf8_lossy(&dir).into_owned())
    }
}

impl RegistryInterface for GitHubRegistry {
    fn get_kit(&self, kit_name: &str) -> Result<Kit> {
        let repository_dir =
            self.download_repository(&GitHubRegistryIdentity::from_url(kit_name)?)?;

        self.kit_factory
            .create_kit_from_absolute_path(&repository_dir)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
