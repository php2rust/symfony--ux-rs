//! Helpers of the tests: exception checks, PHP array literals, and the
//! kits of `TestHelperTrait`.
//!
//! Upstream: symfony/ux-toolkit tests/TestHelperTrait.php

use std::fmt::Debug;
use std::fs;

use php_pcre::Pcre;
use php_value::{Key, PhpArray, Value};
use symfony_filesystem::{Filesystem, MirrorOptions};
use symfony_ux_toolkit::Error;
use symfony_ux_toolkit::kit::{Kit, KitFactory, KitManifest, KitSynchronizer};
use symfony_ux_toolkit::recipe::{RecipeManifest, RecipeSynchronizer, RecipeType};
use tempfile::TempDir;

/// `expectException($class)` and `expectExceptionMessage($message)` (a
/// substring, as PHPUnit checks it).
#[track_caller]
pub fn assert_error<T: Debug>(result: Result<T, Error>, class: &str, message: &str) {
    let error = result.expect_err("an exception");
    assert!(error.is_a(class), "{error} is not a {class}");
    assert!(
        error.message().contains(message),
        "\"{}\" does not contain \"{message}\"",
        error.message()
    );
}

/// The class `\InvalidArgumentException`.
pub const INVALID_ARGUMENT: &str = "InvalidArgumentException";

/// A PHP array literal: `[key => value, ...]`.
pub fn map<K: Into<Key>>(entries: impl IntoIterator<Item = (K, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// A PHP list of strings, as a value.
pub fn strings(items: &[&str]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|item| Value::from(*item))))
}

/// `__DIR__.'/../kits'`: the kits the crate ships.
pub fn kits_dir() -> String {
    format!("{}/kits", env!("CARGO_MANIFEST_DIR"))
}

/// `__DIR__.'/Fixtures'`: the fixtures of the tests.
pub fn fixtures_dir() -> String {
    format!("{}/tests/data/Fixtures", env!("CARGO_MANIFEST_DIR"))
}

/// A directory that stands for `__DIR__` where upstream only needs some
/// absolute path.
pub fn test_dir() -> String {
    format!("{}/tests", env!("CARGO_MANIFEST_DIR"))
}

/// `TestHelperTrait::getLocalKitPath($kitName)`.
pub fn local_kit_path(kit_name: &str) -> String {
    format!("{}/{kit_name}", kits_dir())
}

/// `TestHelperTrait::createLocalKit($kitName)`.
pub fn create_local_kit(kit_name: &str) -> Kit {
    create_kit_at(&local_kit_path(kit_name))
}

/// `TestHelperTrait::getFixtureKitPath($kitName)`.
pub fn fixture_kit_path(kit_name: &str) -> String {
    format!("{}/kits/{kit_name}", fixtures_dir())
}

/// `TestHelperTrait::createFixtureKit($kitName)`.
pub fn create_fixture_kit(kit_name: &str) -> Kit {
    create_kit_at(&fixture_kit_path(kit_name))
}

fn create_kit_at(path: &str) -> Kit {
    let json = fs::read_to_string(format!("{path}/manifest.json")).unwrap();
    Kit::new(path, KitManifest::from_json(&json).unwrap()).unwrap()
}

/// `new KitManifest('foo', 'Description', 'MIT', 'https://example.com')`.
pub fn foo_manifest() -> KitManifest {
    KitManifest::new("foo", "Description", "MIT", "https://example.com").unwrap()
}

/// `new RecipeManifest($type, $name, [])`.
pub fn recipe_manifest(r#type: RecipeType, name: &str) -> RecipeManifest {
    RecipeManifest::new(r#type, name, Vec::new()).unwrap()
}

/// `$factory->createKitFromAbsolutePath(self::getFixtureKitPath($name))`
/// with the real `KitFactory`.
pub fn load_fixture_kit(kit_name: &str) -> Kit {
    load_kit_at(&fixture_kit_path(kit_name))
}

/// `$kitFactory->createKitFromAbsolutePath($path)` with the real
/// `KitFactory`.
pub fn load_kit_at(path: &str) -> Kit {
    KitFactory::new(
        Filesystem::new(),
        KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
    )
    .create_kit_from_absolute_path(path)
    .unwrap()
}

/// The fixture kit `with-kit-files`, copied to a temporary directory with
/// its three font files. Upstream's are short made-up `.woff2` files; the
/// repository keeps no binary files.
pub struct KitFiles {
    directory: TempDir,
}

impl KitFiles {
    pub fn new() -> Self {
        let directory = tempfile::Builder::new()
            .prefix("ux_toolkit_kit_files_")
            .tempdir()
            .unwrap();
        let this = Self { directory };
        let filesystem = Filesystem::new();
        filesystem
            .mirror(
                fixture_kit_path("with-kit-files").as_bytes(),
                this.path().as_bytes(),
                None,
                MirrorOptions::default(),
            )
            .unwrap();
        for (file, contents) in [
            ("assets/fonts/Inter-Regular.woff2", "fake-regular"),
            ("assets/fonts/Inter-SemiBold.woff2", "fake-semibold"),
            ("heading/assets/fonts/Inter-Regular.woff2", "fake-heading"),
        ] {
            filesystem
                .dump_file(
                    format!("{}/{file}", this.path()).as_bytes(),
                    format!("wOF2\0\u{1}\0\0{contents}").as_bytes(),
                )
                .unwrap();
        }
        this
    }

    /// `self::getFixtureKitPath('with-kit-files')`.
    pub fn path(&self) -> String {
        format!("{}/with-kit-files", self.directory.path().to_str().unwrap())
    }

    /// The synchronized kit.
    pub fn kit(&self) -> Kit {
        load_kit_at(&self.path())
    }
}

/// `$this->filesystem->symlink($target, $link)`; whether the link was made.
/// Windows gives this right only to some users.
pub fn symlink(target: &str, link: &str) -> bool {
    let made = Filesystem::new().symlink(target.as_bytes(), link.as_bytes());
    assert!(cfg!(windows) || made.is_ok(), "{made:?}");
    made.is_ok()
}

/// Every match of `pattern` (PCRE) in `subject`: the text of each group.
pub fn preg_match_all(pattern: &str, subject: &str) -> Vec<Vec<String>> {
    let re = Pcre::new(pattern.as_bytes()).unwrap();
    let mut matches = Vec::new();
    let mut offset = 0;
    while let Some(groups) = re.captures_from(subject.as_bytes(), offset).unwrap() {
        let (start, end) = groups[0].unwrap();
        matches.push(
            groups
                .iter()
                .map(|group| group.map_or("", |(s, e)| &subject[s..e]).to_owned())
                .collect(),
        );
        offset = end.max(start + 1);
        if offset > subject.len() {
            break;
        }
    }
    matches
}
