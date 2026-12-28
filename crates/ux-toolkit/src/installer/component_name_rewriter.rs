//! `ComponentNameRewriter`: prefixes the names of the installed components
//! in the copied templates.
//!
//! Upstream: symfony/ux-toolkit src/Installer/ComponentNameRewriter.php

use std::collections::HashSet;

use crate::exception::Result;
use crate::installer::InstallationDirectories;
use crate::kit::Kit;
use crate::regex;

/// `final class ComponentNameRewriter`: prefixes the references to the
/// components of a kit, once they are installed in a sub-directory of the
/// components root (e.g. `<twig:Button>` becomes `<twig:ui:Button>`).
#[derive(Debug, Clone, Default)]
pub struct ComponentNameRewriter {
    names: HashSet<String>,
    prefix: String,
}

impl ComponentNameRewriter {
    /// `new ComponentNameRewriter($names, $prefix)`: `names` are the
    /// components to prefix.
    pub fn new(
        names: impl IntoIterator<Item = impl Into<String>>,
        prefix: impl Into<String>,
    ) -> Self {
        Self {
            names: names.into_iter().map(Into::into).collect(),
            prefix: prefix.into(),
        }
    }

    /// `forKit($kit, $prefix)`: prefixes the components that the recipes of
    /// the kit install through the `%COMPONENTS_DIR%` placeholder.
    ///
    /// # Errors
    ///
    /// The errors of [`Recipe::get_files`](crate::recipe::Recipe::get_files).
    pub fn for_kit(kit: &Kit, prefix: &str) -> Result<Self> {
        if prefix.is_empty() {
            return Ok(Self::default());
        }

        let mut names = HashSet::new();
        for recipe in kit.get_recipes(None) {
            for file in recipe.get_files()? {
                if let Some(name) = file
                    .destination_relative_path_name
                    .strip_prefix(InstallationDirectories::COMPONENTS_DIR_PLACEHOLDER)
                    .and_then(|path| path.strip_prefix('/'))
                    .and_then(|path| path.strip_suffix(".html.twig"))
                {
                    names.insert(name.replace('/', ":"));
                }
            }
        }

        Ok(Self {
            names,
            prefix: prefix.to_owned(),
        })
    }

    /// `rewrite($contents)`.
    pub fn rewrite(&self, contents: &str) -> String {
        if self.prefix.is_empty() || self.names.is_empty() {
            return contents.to_owned();
        }

        // "<twig:Button" and "</twig:Dialog:Content"
        let contents = regex::replace_callback("/(<\\/?twig:)([\\w:-]+)/", contents, |found| {
            if self.names.contains(found.get(2)) {
                format!("{}{}{}", found.get(1), self.prefix, found.get(2))
            } else {
                found.get(0).to_owned()
            }
        });

        // "component('Button'" and "component("Dialog:Content""
        regex::replace_callback(
            "/(\\bcomponent\\(\\s*(['\"]))([\\w:-]+)(\\2)/",
            &contents,
            |found| {
                if self.names.contains(found.get(3)) {
                    format!(
                        "{}{}{}{}",
                        found.get(1),
                        self.prefix,
                        found.get(3),
                        found.get(4)
                    )
                } else {
                    found.get(0).to_owned()
                }
            },
        )
    }
}
