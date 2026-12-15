//! `Recipe`: one recipe of a kit (a component or a block), its files and
//! its documentation.
//!
//! Upstream: symfony/ux-toolkit src/Recipe/Recipe.php

use std::collections::HashSet;
use std::sync::OnceLock;

use symfony_filesystem::path::Path;
use symfony_finder::Finder;
use symfony_string::AbstractString;
use symfony_string::slugger::{AsciiSlugger, SluggerInterface};

use crate::component::component_doc_scanner::php_trim;
use crate::exception::{Error, Result};
use crate::file::File;
use crate::markdown::CodeOptions;
use crate::recipe::RecipeManifest;
use crate::regex;

/// One runnable example of a recipe: a fenced code block whose info
/// string carries `{"preview": true, ...}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    /// `id`: unique within the recipe.
    pub id: String,
    /// `language`.
    pub language: String,
    /// `code`.
    pub code: String,
    /// `options`.
    pub options: CodeOptions,
}

/// `final class Recipe`.
#[derive(Debug, Clone)]
pub struct Recipe {
    /// `$name`.
    pub name: String,
    /// `$absolutePath`.
    pub absolute_path: String,
    /// `$manifest`.
    pub manifest: RecipeManifest,
    /// `$doc`: the recipe's README.md.
    pub doc: Option<String>,
    files: OnceLock<Vec<File>>,
}

impl PartialEq for Recipe {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.absolute_path == other.absolute_path
            && self.manifest == other.manifest
            && self.doc == other.doc
    }
}

impl Eq for Recipe {}

/// Whitespace as PHP's `ltrim()` strips it.
const PHP_WHITESPACE: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

impl Recipe {
    /// `new Recipe($name, $absolutePath, $manifest, $doc)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when the path is not absolute.
    pub fn new(
        name: impl Into<String>,
        absolute_path: impl Into<String>,
        manifest: RecipeManifest,
        doc: Option<String>,
    ) -> Result<Self> {
        let absolute_path = absolute_path.into();
        if !Path::is_absolute(absolute_path.as_bytes()) {
            return Err(Error::invalid_argument(format!(
                "Kit path \"{absolute_path}\" is not absolute."
            )));
        }
        Ok(Self {
            name: name.into(),
            absolute_path,
            manifest,
            doc,
            files: OnceLock::new(),
        })
    }

    /// `getDescription()`: the first paragraph of the README, right after
    /// the title heading, or `None` when the recipe ships no README or
    /// opens with something other than a title and a description.
    pub fn get_description(&self) -> Option<String> {
        let doc = self.doc.as_deref()?;
        let blocks = regex::split("/\\R\\s*\\R/", php_trim(doc), 3);
        if blocks.len() < 2
            || !blocks[0]
                .trim_start_matches(PHP_WHITESPACE)
                .starts_with("# ")
        {
            return None;
        }
        let description = php_trim(&blocks[1]);
        if description.is_empty() || description.starts_with('#') || description.starts_with(":::")
        {
            return None;
        }
        Some(description.to_owned())
    }

    /// `getExamples()`: the recipe's runnable examples, each with an id
    /// unique within the recipe (the slug of the closest heading above
    /// it, or `default` under the title or without heading).
    pub fn get_examples(&self) -> Vec<Example> {
        let Some(doc) = self.doc.as_deref() else {
            return Vec::new();
        };
        let matches = regex::all(
            "/^```(?<language>\\S+)\\h+(?<json>\\{.*?\\})\\h*$\\R(?<code>.*?)\\R```\\h*$/ms",
            doc,
        );

        let slugger = AsciiSlugger::default();
        let mut used_ids = HashSet::new();
        let mut examples = Vec::new();
        for found in matches {
            let Some(options) = CodeOptions::from_info_json(found.name("json")) else {
                continue;
            };

            let doc_before = doc.get(..found.start()).unwrap_or_default();
            let base_id = Self::example_base_id(doc_before, &slugger);
            let mut id = base_id.clone();
            let mut i = 2;
            while used_ids.contains(&id) {
                id = format!("{base_id}-{i}");
                i += 1;
            }
            used_ids.insert(id.clone());

            examples.push(Example {
                id,
                language: found.name("language").to_owned(),
                code: found.name("code").to_owned(),
                options,
            });
        }
        examples
    }

    /// `getFiles()`: the files of the recipe, read once from disk.
    ///
    /// # Errors
    ///
    /// The finder's exception for a missing copy-files directory, or an
    /// `\InvalidArgumentException` for a file whose path is invalid.
    pub fn get_files(&self) -> Result<&[File]> {
        if let Some(files) = self.files.get() {
            return Ok(files);
        }
        let mut files = Vec::new();
        for (source, destination) in &self.manifest.copy_files {
            let directory = join(&[&self.absolute_path, source])?;
            let mut finder = Finder::new();
            finder
                .r#in(directory.as_str())
                .map_err(|e| Error::finder(&e))?
                .sort_by_name(false)
                .files();
            for file in finder.get_iterator().map_err(|e| Error::finder(&e))? {
                let file = file.map_err(|e| Error::finder(&e))?;
                let relative = String::from_utf8_lossy(file.get_relative_pathname()).into_owned();
                files.push(File::new(
                    join(&[source, &relative])?,
                    join(&[destination, &relative])?,
                )?);
            }
        }
        Ok(self.files.get_or_init(|| files))
    }

    fn example_base_id(doc_before: &str, slugger: &AsciiSlugger) -> String {
        let prose = regex::replace("/^```.*?^```\\h*$/ms", "", doc_before);
        let Some(heading) = regex::all("/^(#{1,6})\\h+(.+)$/m", &prose).pop() else {
            return "default".to_owned();
        };
        if heading.get(1) == "#" {
            return "default".to_owned();
        }
        // The slugger only fails for a locale it cannot load; it is given none.
        let slug = slugger
            .slug(heading.get(2), "-", None)
            .map_or_else(|_| String::new(), |slug| slug.lower().to_string());
        if slug.is_empty() {
            "default".to_owned()
        } else {
            slug
        }
    }
}

/// `Path::join(...$paths)` of UTF-8 paths.
pub(crate) fn join(paths: &[&str]) -> Result<String> {
    let parts: Vec<&[u8]> = paths.iter().map(|p| p.as_bytes()).collect();
    Path::join(&parts)
        .map(|joined| String::from_utf8_lossy(&joined).into_owned())
        .map_err(|e| Error::runtime(e.to_string()))
}
