//! Upstream: symfony/ux-toolkit tests/Installer/PoolTest.php

use symfony_ux_toolkit::File;
use symfony_ux_toolkit::dependency::{
    ConstraintVersion, ImportmapPackageDependency, NpmPackageDependency, PhpPackageDependency,
};
use symfony_ux_toolkit::installer::Pool;
use symfony_ux_toolkit::recipe::{Recipe, RecipeType};

use crate::support::{recipe_manifest, test_dir};

fn recipe() -> Recipe {
    Recipe::new(
        "test-recipe",
        test_dir(),
        recipe_manifest(RecipeType::Component, "Test Recipe"),
        None,
    )
    .unwrap()
}

fn php(name: &str, version: Option<&str>) -> PhpPackageDependency {
    PhpPackageDependency::new(name, version.map(ConstraintVersion::new)).unwrap()
}

fn npm(name: &str, version: Option<&str>) -> NpmPackageDependency {
    NpmPackageDependency::new(name, version.map(ConstraintVersion::new)).unwrap()
}

/// `(string) $pool->get...Dependencies()[$name]`.
fn dependency_string<D: ToString>(dependencies: &[(String, D)], name: &str) -> String {
    dependencies
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, dependency)| dependency.to_string())
        .unwrap()
}

#[test]
fn testCanAddFiles() {
    let mut pool = Pool::new();

    assert_eq!(pool.get_files().len(), 0);

    let recipe = recipe();
    pool.add_file(
        &recipe,
        File::new("path/to/file.html.twig", "file.html.twig").unwrap(),
    );
    pool.add_file(
        &recipe,
        File::new("path/to/another-file.html.twig", "another-file.html.twig").unwrap(),
    );

    assert_eq!(pool.get_files().len(), 1);
    assert_eq!(pool.files_of(&recipe.absolute_path).unwrap().len(), 2);
}

#[test]
fn testCantAddSameFileTwice() {
    let mut pool = Pool::new();

    let recipe = recipe();
    pool.add_file(
        &recipe,
        File::new("path/to/file.html.twig", "file.html.twig").unwrap(),
    );
    pool.add_file(
        &recipe,
        File::new("path/to/file.html.twig", "file.html.twig").unwrap(),
    );

    assert_eq!(pool.get_files().len(), 1);
}

#[test]
fn testCanAddPhpPackageDependencies() {
    let mut pool = Pool::new();

    pool.add_php_package_dependency(php("twig/html-extra", None));

    assert_eq!(pool.get_php_package_dependencies().len(), 1);
}

#[test]
fn testCantAddSamePhpPackageDependencyTwice() {
    let mut pool = Pool::new();

    pool.add_php_package_dependency(php("twig/html-extra", None));
    pool.add_php_package_dependency(php("twig/html-extra", None));

    assert_eq!(pool.get_php_package_dependencies().len(), 1);
}

#[test]
fn testCanAddPhpPackageDependencyWithHigherVersion() {
    let mut pool = Pool::new();

    pool.add_php_package_dependency(php("twig/html-extra", Some("^3.11.0")));

    assert_eq!(pool.get_php_package_dependencies().len(), 1);
    assert_eq!(
        dependency_string(pool.get_php_package_dependencies(), "twig/html-extra"),
        "twig/html-extra:^3.11.0"
    );

    pool.add_php_package_dependency(php("twig/html-extra", Some("^3.12.0")));

    assert_eq!(pool.get_php_package_dependencies().len(), 1);
    assert_eq!(
        dependency_string(pool.get_php_package_dependencies(), "twig/html-extra"),
        "twig/html-extra:^3.12.0"
    );

    pool.add_php_package_dependency(php("twig/html-extra", Some("^3.11.0")));

    assert_eq!(pool.get_php_package_dependencies().len(), 1);
    assert_eq!(
        dependency_string(pool.get_php_package_dependencies(), "twig/html-extra"),
        "twig/html-extra:^3.12.0"
    );
}

#[test]
fn testCanAddNpmPackageDependencies() {
    let mut pool = Pool::new();

    pool.add_npm_package_dependency(npm("tailwindcss", None));

    assert_eq!(pool.get_npm_package_dependencies().len(), 1);
}

#[test]
fn testCantAddSameNpmPackageDependencyTwice() {
    let mut pool = Pool::new();

    pool.add_npm_package_dependency(npm("tailwindcss", None));
    pool.add_npm_package_dependency(npm("tailwindcss", None));

    assert_eq!(pool.get_npm_package_dependencies().len(), 1);
}

#[test]
fn testCanAddNpmPackageDependencyWithHigherVersion() {
    let mut pool = Pool::new();

    pool.add_npm_package_dependency(npm("tailwindcss", Some("^3.0.0")));

    assert_eq!(pool.get_npm_package_dependencies().len(), 1);
    assert_eq!(
        dependency_string(pool.get_npm_package_dependencies(), "tailwindcss"),
        "tailwindcss@^3.0.0"
    );

    pool.add_npm_package_dependency(npm("tailwindcss", Some("^4.0.0")));

    assert_eq!(pool.get_npm_package_dependencies().len(), 1);
    assert_eq!(
        dependency_string(pool.get_npm_package_dependencies(), "tailwindcss"),
        "tailwindcss@^4.0.0"
    );

    pool.add_npm_package_dependency(npm("tailwindcss", Some("^3.0.0")));

    assert_eq!(pool.get_npm_package_dependencies().len(), 1);
    assert_eq!(
        dependency_string(pool.get_npm_package_dependencies(), "tailwindcss"),
        "tailwindcss@^4.0.0"
    );
}

#[test]
fn testCanAddImportmapPackageDependencies() {
    let mut pool = Pool::new();

    pool.add_importmap_package_dependency(ImportmapPackageDependency::new("@hotwired/stimulus"));

    assert_eq!(pool.get_importmap_package_dependencies().len(), 1);
}

#[test]
fn testCantAddSameImportmapPackageDependencyTwice() {
    let mut pool = Pool::new();

    pool.add_importmap_package_dependency(ImportmapPackageDependency::new("@hotwired/stimulus"));
    pool.add_importmap_package_dependency(ImportmapPackageDependency::new("@hotwired/stimulus"));

    assert_eq!(pool.get_importmap_package_dependencies().len(), 1);
}
