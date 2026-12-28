//! `Pool`: the files and package dependencies of a recipe and of the
//! recipes it depends on.
//!
//! Upstream: symfony/ux-toolkit src/Installer/Pool.php

use crate::dependency::{ImportmapPackageDependency, NpmPackageDependency, PhpPackageDependency};
use crate::file::File;

/// An ordered map, as a PHP array keyed by strings.
type Ordered<V> = Vec<(String, V)>;

fn entry<'a, V>(map: &'a mut Ordered<V>, key: &str) -> Option<&'a mut V> {
    map.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn set<V>(map: &mut Ordered<V>, key: &str, value: V) {
    if let Some(slot) = entry(map, key) {
        *slot = value;
    } else {
        map.push((key.to_owned(), value));
    }
}

/// `final class Pool`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pool {
    files: Ordered<Ordered<File>>,
    php_package_dependencies: Ordered<PhpPackageDependency>,
    npm_package_dependencies: Ordered<NpmPackageDependency>,
    importmap_package_dependencies: Ordered<ImportmapPackageDependency>,
}

impl Pool {
    /// `new Pool()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `addFile($sourceAbsolutePath, $file)`: `source_absolute_path` is the
    /// directory of the kit or recipe the file comes from; its first file
    /// for a destination wins.
    pub fn add_file(&mut self, source_absolute_path: &str, file: File) {
        let files = if let Some(files) = entry(&mut self.files, source_absolute_path) {
            files
        } else {
            self.files
                .push((source_absolute_path.to_owned(), Vec::new()));
            let last = self.files.len() - 1;
            &mut self.files[last].1
        };
        if entry(files, &file.destination_relative_path_name).is_none() {
            files.push((file.destination_relative_path_name.clone(), file));
        }
    }

    /// `getFiles()`: kit and recipe paths to destinations to files.
    pub fn get_files(&self) -> &[(String, Vec<(String, File)>)] {
        &self.files
    }

    /// The files of one kit or recipe path (`getFiles()[$absolutePath]`).
    pub fn files_of(&self, source_absolute_path: &str) -> Option<&[(String, File)]> {
        self.files
            .iter()
            .find(|(path, _)| path == source_absolute_path)
            .map(|(_, files)| files.as_slice())
    }

    /// `addPhpPackageDependency($dependency)`: kept when new, or of a higher
    /// version.
    pub fn add_php_package_dependency(&mut self, dependency: PhpPackageDependency) {
        if let Some(existing) = entry(&mut self.php_package_dependencies, &dependency.name)
            && !dependency.is_higher_than(existing)
        {
            return;
        }
        let name = dependency.name.clone();
        set(&mut self.php_package_dependencies, &name, dependency);
    }

    /// `getPhpPackageDependencies()`, keyed by name.
    pub fn get_php_package_dependencies(&self) -> &[(String, PhpPackageDependency)] {
        &self.php_package_dependencies
    }

    /// `addNpmPackageDependency($dependency)`: kept when new, or of a higher
    /// version.
    pub fn add_npm_package_dependency(&mut self, dependency: NpmPackageDependency) {
        if let Some(existing) = entry(&mut self.npm_package_dependencies, &dependency.name)
            && !dependency.is_higher_than(existing)
        {
            return;
        }
        let name = dependency.name.clone();
        set(&mut self.npm_package_dependencies, &name, dependency);
    }

    /// `getNpmPackageDependencies()`, keyed by name.
    pub fn get_npm_package_dependencies(&self) -> &[(String, NpmPackageDependency)] {
        &self.npm_package_dependencies
    }

    /// `addImportmapPackageDependency($dependency)`: kept when new, or of a
    /// higher version.
    pub fn add_importmap_package_dependency(&mut self, dependency: ImportmapPackageDependency) {
        if let Some(existing) = entry(
            &mut self.importmap_package_dependencies,
            &dependency.package,
        ) && !dependency.is_higher_than(existing)
        {
            return;
        }
        let package = dependency.package.clone();
        set(
            &mut self.importmap_package_dependencies,
            &package,
            dependency,
        );
    }

    /// `getImportmapPackageDependencies()`, keyed by package.
    pub fn get_importmap_package_dependencies(&self) -> &[(String, ImportmapPackageDependency)] {
        &self.importmap_package_dependencies
    }

    /// The parts of the pool, for the installation report.
    pub(crate) fn into_dependencies(
        self,
    ) -> (
        Ordered<PhpPackageDependency>,
        Ordered<NpmPackageDependency>,
        Ordered<ImportmapPackageDependency>,
    ) {
        (
            self.php_package_dependencies,
            self.npm_package_dependencies,
            self.importmap_package_dependencies,
        )
    }
}
