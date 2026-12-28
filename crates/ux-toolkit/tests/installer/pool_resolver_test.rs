//! Upstream: symfony/ux-toolkit tests/Installer/PoolResolverTest.php

use symfony_filesystem::Filesystem;
use symfony_ux_toolkit::dependency::{
    ConstraintVersion, Dependency, ImportmapPackageDependency, NpmPackageDependency,
    PhpPackageDependency, RecipeDependency,
};
use symfony_ux_toolkit::installer::{Pool, PoolResolver};
use symfony_ux_toolkit::kit::KitSynchronizer;
use symfony_ux_toolkit::recipe::RecipeSynchronizer;

use crate::support::{KitFiles, create_fixture_kit, create_local_kit};

fn kit_synchronizer() -> KitSynchronizer {
    KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer)
}

/// `array_keys($pool->getFiles()[$absolutePath])`.
fn file_keys<'a>(pool: &'a Pool, absolute_path: &str) -> Vec<&'a str> {
    pool.files_of(absolute_path)
        .unwrap()
        .iter()
        .map(|(destination, _)| destination.as_str())
        .collect()
}

fn php(name: &str, version: &str) -> PhpPackageDependency {
    PhpPackageDependency::new(name, Some(ConstraintVersion::new(version).unwrap())).unwrap()
}

fn npm(name: &str, version: &str) -> NpmPackageDependency {
    NpmPackageDependency::new(name, Some(ConstraintVersion::new(version).unwrap())).unwrap()
}

fn keyed<D: Clone>(entries: &[(&str, D)]) -> Vec<(String, D)> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

#[test]
fn testCanResolveDependencies() {
    let mut kit = create_local_kit("shadcn");
    kit_synchronizer().synchronize(&mut kit).unwrap();

    let pool_resolver = PoolResolver;

    let recipe_button = kit.get_recipe("button", None).unwrap();
    let pool = pool_resolver
        .resolve_for_recipe(&kit, recipe_button)
        .unwrap();

    assert_eq!(
        file_keys(&pool, &recipe_button.absolute_path),
        ["%COMPONENTS_DIR%/Button.html.twig"]
    );
    assert_eq!(pool.get_php_package_dependencies().len(), 4);

    let recipe_table = kit.get_recipe("table", None).unwrap();
    let pool = pool_resolver
        .resolve_for_recipe(&kit, recipe_table)
        .unwrap();

    assert_eq!(
        file_keys(&pool, &recipe_table.absolute_path),
        [
            "%COMPONENTS_DIR%/Table.html.twig",
            "%COMPONENTS_DIR%/Table/Body.html.twig",
            "%COMPONENTS_DIR%/Table/Caption.html.twig",
            "%COMPONENTS_DIR%/Table/Cell.html.twig",
            "%COMPONENTS_DIR%/Table/Footer.html.twig",
            "%COMPONENTS_DIR%/Table/Head.html.twig",
            "%COMPONENTS_DIR%/Table/Header.html.twig",
            "%COMPONENTS_DIR%/Table/Row.html.twig",
        ]
    );
    assert_eq!(pool.get_php_package_dependencies().len(), 3);
}

#[test]
fn testCanHandleCircularRecipeDependencies() {
    let mut kit = create_fixture_kit("with-circular-components-dependencies");
    kit_synchronizer().synchronize(&mut kit).unwrap();

    let pool_resolver = PoolResolver;

    let recipe_a = kit.get_recipe("a", None).unwrap();
    let recipe_b = kit.get_recipe("b", None).unwrap();
    let recipe_c = kit.get_recipe("c", None).unwrap();

    assert_eq!(
        recipe_a.manifest.dependencies,
        [Dependency::Recipe(RecipeDependency::new("b"))]
    );
    assert_eq!(
        recipe_b.manifest.dependencies,
        [Dependency::Recipe(RecipeDependency::new("c"))]
    );
    assert_eq!(
        recipe_c.manifest.dependencies,
        [Dependency::Recipe(RecipeDependency::new("a"))]
    );

    let pool = pool_resolver.resolve_for_recipe(&kit, recipe_a).unwrap();

    assert_eq!(pool.get_files().len(), 3);
    assert_eq!(
        file_keys(&pool, &recipe_a.absolute_path),
        ["templates/components/A.html.twig"]
    );
    assert_eq!(
        file_keys(&pool, &recipe_b.absolute_path),
        ["templates/components/B.html.twig"]
    );
    assert_eq!(
        file_keys(&pool, &recipe_c.absolute_path),
        ["templates/components/C.html.twig"]
    );
    assert_eq!(pool.get_php_package_dependencies().len(), 0);
}

#[test]
fn testCanHandleAllPossibleDependencies() {
    let mut kit = create_fixture_kit("with-many-dependencies");
    kit_synchronizer().synchronize(&mut kit).unwrap();

    let pool_resolver = PoolResolver;

    let recipe_alert = kit.get_recipe("alert", None).unwrap();
    let recipe_button = kit.get_recipe("button", None).unwrap();

    assert_eq!(
        recipe_alert.manifest.dependencies,
        [
            Dependency::Recipe(RecipeDependency::new("button")),
            Dependency::PhpPackage(php("twig/html-extra", "^3.12.0")),
            Dependency::PhpPackage(php("tales-from-a-dev/twig-tailwind-extra", "^1.0.0")),
            Dependency::NpmPackage(npm("tailwindcss", "^4.0.0")),
            Dependency::NpmPackage(npm("@tailwindplus/elements", "1")),
            Dependency::ImportmapPackage(
                ImportmapPackageDependency::new("@hotwired/stimulus", None).unwrap()
            ),
        ]
    );

    assert_eq!(
        recipe_button.manifest.dependencies,
        [
            Dependency::PhpPackage(php("twig/html-extra", "^3.12.0")),
            Dependency::PhpPackage(php("another/php-package", "^2.0")),
            Dependency::NpmPackage(npm("another-npm-package", "^1.0.0")),
            Dependency::ImportmapPackage(
                ImportmapPackageDependency::new("another-importmap-package", None).unwrap()
            ),
        ]
    );

    let pool = pool_resolver
        .resolve_for_recipe(&kit, recipe_alert)
        .unwrap();

    assert_eq!(pool.get_files().len(), 0);

    assert_eq!(
        pool.get_php_package_dependencies(),
        keyed(&[
            ("global/php-package", php("global/php-package", "^4.0")),
            ("twig/html-extra", php("twig/html-extra", "^3.12.0")),
            (
                "tales-from-a-dev/twig-tailwind-extra",
                php("tales-from-a-dev/twig-tailwind-extra", "^1.0.0")
            ),
            ("another/php-package", php("another/php-package", "^2.0")),
        ])
    );

    assert_eq!(
        pool.get_npm_package_dependencies(),
        keyed(&[
            ("global-npm-package", npm("global-npm-package", "^3.0")),
            ("tailwindcss", npm("tailwindcss", "^4.0.0")),
            ("@tailwindplus/elements", npm("@tailwindplus/elements", "1")),
            ("another-npm-package", npm("another-npm-package", "^1.0.0")),
        ])
    );

    assert_eq!(
        pool.get_importmap_package_dependencies(),
        keyed(&[
            (
                "global-importmap-package",
                ImportmapPackageDependency::new("global-importmap-package", None).unwrap()
            ),
            (
                "@hotwired/stimulus",
                ImportmapPackageDependency::new("@hotwired/stimulus", None).unwrap()
            ),
            (
                "another-importmap-package",
                ImportmapPackageDependency::new("another-importmap-package", None).unwrap()
            ),
        ])
    );
}

#[test]
fn testResolvesTheKitFiles() {
    let kit_files = KitFiles::new();
    let kit = kit_files.kit();

    let recipe = kit.get_recipe("button", None).unwrap();
    let pool = PoolResolver.resolve_for_recipe(&kit, recipe).unwrap();

    let directories: Vec<&str> = pool
        .get_files()
        .iter()
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!(directories, [&kit.absolute_path, &recipe.absolute_path]);
    assert_eq!(
        file_keys(&pool, &kit.absolute_path),
        [
            "assets/fonts/Inter-Regular.woff2",
            "assets/fonts/Inter-SemiBold.woff2"
        ]
    );
}
