//! `GitHubRegistryIdentity`: the author, repository and version of a
//! GitHub kit name.
//!
//! Upstream: symfony/ux-toolkit src/Registry/GitHubRegistryIdentity.php

use crate::exception::{Error, Result};
use crate::regex;

/// `GitHubRegistry::RE_GITHUB_KIT`.
pub const RE_GITHUB_KIT: &str = "/^(?:https:\\/\\/)?(github\\.com)\\/(?<authorName>[\\w-]+)\\/(?<repositoryName>[\\w-]+)(?::(?<version>[\\w._-]+))?$/";

/// `final class GitHubRegistryIdentity`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubRegistryIdentity {
    /// `$authorName`.
    pub author_name: String,
    /// `$repositoryName`.
    pub repository_name: String,
    /// `$version`.
    pub version: String,
}

impl GitHubRegistryIdentity {
    /// `GitHubRegistryIdentity::fromUrl($url)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for a name that is not a GitHub kit
    /// name.
    pub fn from_url(url: &str) -> Result<Self> {
        let Some(matches) = regex::first(RE_GITHUB_KIT, url) else {
            return Err(Error::invalid_argument(
                "The kit name is invalid, it must be a valid GitHub kit name.",
            ));
        };
        let author_name = non_empty(matches.name("authorName")).ok_or_else(|| {
            Error::invalid_argument("Unable to extract the author name from the URL.")
        })?;
        let repository_name = non_empty(matches.name("repositoryName")).ok_or_else(|| {
            Error::invalid_argument("Unable to extract the repository name from the URL.")
        })?;
        // `$matches['version'] ?? 'main'`: an unmatched trailing group is
        // not in `$matches`.
        let version = non_empty(matches.name("version")).unwrap_or("main");
        Ok(Self {
            author_name: author_name.to_owned(),
            repository_name: repository_name.to_owned(),
            version: version.to_owned(),
        })
    }
}

fn non_empty(value: &str) -> Option<&str> {
    (!value.is_empty()).then_some(value)
}
