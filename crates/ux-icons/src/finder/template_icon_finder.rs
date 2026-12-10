//! Port of `Symfony\UX\Icons\Finder\TemplateIconFinder` (internal): the
//! icon names in the application's Twig templates (quoted
//! `prefix:name` strings) and the SVG files at the root of the icon
//! directory.
//!
//! A finder is shared (`Send + Sync`) and twig-rs's loaders are not, so
//! the finder takes what `templateFiles($twig->getLoader())` reads of the
//! loader: the paths of each `FilesystemLoader` (a `ChainLoader` gives
//! those of its loaders, in order), read again on each `icons()`.
//! [`filesystem_loader_paths()`] gives them for a twig-rs
//! `FilesystemLoader`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/Finder/TemplateIconFinder.php

use std::iter;

use php_pcre::Pcre;
use symfony_finder::exception::Error as FinderError;
use symfony_finder::{Finder, fs};
use twig::loader::{FilesystemLoader, MAIN_NAMESPACE};

use crate::exception::Error;
use crate::icon_finder_interface::{IconFinderInterface, IconNames};

/// `TemplateIconFinder::class`.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Finder\\TemplateIconFinder";

/// The template directories of the Twig loader: one list of paths per
/// `FilesystemLoader`, in the loader chain's order.
pub type TemplateDirectories = Box<dyn Fn() -> Vec<Vec<String>> + Send + Sync>;

/// `$loader->getPaths()` followed by `$loader->getPaths($namespace)` of
/// each namespace (the main namespace is one of them, so its paths come
/// twice, as in PHP).
#[must_use]
pub fn filesystem_loader_paths(loader: &FilesystemLoader) -> Vec<String> {
    let mut paths = loader.paths(MAIN_NAMESPACE);
    for namespace in loader.namespaces() {
        paths.extend(loader.paths(&namespace));
    }
    paths
}

/// `final class TemplateIconFinder implements IconFinderInterface`.
pub struct TemplateIconFinder {
    /// What `$twig->getLoader()` gives `templateFiles()`.
    templates: TemplateDirectories,
    /// `$iconDirectory`.
    icon_directory: String,
}

/// A Finder error as the package's error.
fn finder_error(e: &FinderError) -> Error {
    Error::Thrown {
        class: e.class().to_owned(),
        message: e.to_string(),
        runtime: e.class().ends_with("NotFoundException"),
    }
}

impl TemplateIconFinder {
    /// `new TemplateIconFinder($twig, $iconDirectory)`.
    #[must_use]
    pub fn new(templates: TemplateDirectories, icon_directory: impl Into<String>) -> Self {
        Self {
            templates,
            icon_directory: icon_directory.into(),
        }
    }

    /// `templateFiles($loader)`: the `*.twig` files of each loader's
    /// paths.
    fn template_files(&self) -> Result<Vec<Vec<u8>>, Error> {
        let mut files = Vec::new();
        for paths in (self.templates)() {
            if paths.is_empty() {
                continue;
            }
            let mut finder = Finder::new();
            finder
                .files()
                .r#in(paths)
                .map_err(|e| finder_error(&e))?
                .name("*.twig");
            for file in finder.get_iterator().map_err(|e| finder_error(&e))? {
                let file = file.map_err(|e| finder_error(&e))?;
                files.push(file.get_pathname().to_vec());
            }
        }
        Ok(files)
    }

    /// The names `icons()` finds, before `array_unique()`.
    fn found(&self) -> Result<Vec<String>, Error> {
        let mut found = Vec::new();

        // https://regex101.com/r/WGa4iF/1
        let token = "[a-z0-9]+(?:-[a-z0-9]+)*";
        let pattern = format!("#(?:'{token}:{token}')|(?:\"{token}:{token}\")#i");
        let pattern = Pcre::new(pattern.as_bytes())
            .map_err(|e| Error::Runtime(format!("preg_match_all(): {e}")))?;

        // Extract icon names from strings in app templates
        for file in self.template_files()? {
            // file_get_contents() gives false (no match) on failure
            let contents = fs::read(&file).unwrap_or_default();
            let mut offset = 0;
            while offset <= contents.len() {
                let Some(groups) = pattern
                    .captures_from(&contents, offset)
                    .map_err(|e| Error::Runtime(e.to_string()))?
                else {
                    break;
                };
                let Some(Some((start, end))) = groups.first().copied() else {
                    break;
                };
                let name = String::from_utf8_lossy(&contents[start..end]);
                found.push(name.trim_matches(['"', '\'']).to_owned());
                offset = if end > start { end } else { end + 1 };
            }
        }

        // Extract prefix-less SVG files from the root of the icon directory
        if fs::is_dir(self.icon_directory.as_bytes()) {
            let mut icons = Finder::new();
            icons
                .files()
                .r#in(self.icon_directory.as_str())
                .map_err(|e| finder_error(&e))?
                .depth(0)
                .map_err(|e| finder_error(&e))?
                .name("*.svg");
            for icon in icons.get_iterator().map_err(|e| finder_error(&e))? {
                let icon = icon.map_err(|e| finder_error(&e))?;
                let filename = String::from_utf8_lossy(icon.get_filename()).into_owned();
                found.push(
                    filename
                        .strip_suffix(".svg")
                        .map_or_else(|| filename.clone(), str::to_owned),
                );
            }
        }

        Ok(found)
    }
}

impl IconFinderInterface for TemplateIconFinder {
    fn icons(&self) -> IconNames<'_> {
        match self.found() {
            Ok(found) => {
                // array_unique(): the first of equal names is kept
                let mut unique: Vec<String> = Vec::new();
                for name in found {
                    if !unique.contains(&name) {
                        unique.push(name);
                    }
                }
                Box::new(unique.into_iter().map(Ok))
            }
            Err(e) => Box::new(iter::once(Err(e))),
        }
    }
}
