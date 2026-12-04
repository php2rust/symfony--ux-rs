//! tests/Ux/UxPackageReaderTest.php, over a copy of the package's
//! `tests/fixtures/vendor` (the two `package.json` files).
//!
//! Upstream: symfony/stimulus-bundle tests/Ux/UxPackageReaderTest.php

use std::path::PathBuf;

use php_value::{Key, PhpArray, Value};
use rstest::{fixture, rstest};
use symfony_stimulus_bundle::ux::ux_package_reader::UxPackageReader;

use crate::{array, strings};

/// `__DIR__.'/../fixtures'`.
#[fixture]
fn fixtures() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"))
}

fn controller(main: &str, fetch: &str) -> Value {
    let mut config = strings(&[("main", main), ("fetch", fetch)]);
    config.insert("enabled", Value::Bool(true));
    Value::Array(config)
}

#[rstest]
fn testReadPackageMetadata(fixtures: PathBuf) {
    let reader = UxPackageReader::new(&fixtures);

    let metadata = reader
        .read_package_metadata("@fake-vendor/ux-package1")
        .unwrap();
    assert_eq!(
        fixtures.join("vendor/fake-vendor/ux-package1/assets"),
        metadata.package_directory
    );
    assert_eq!("fake-vendor/ux-package1", metadata.package_name);
    let symfony_config = metadata.symfony_config;
    let expected: PhpArray = array(vec![
        (
            "controller_first",
            controller("dist/package-controller-first.js", "eager"),
        ),
        (
            "controller_second",
            controller("dist/package-controller-second.js", "lazy"),
        ),
    ]);
    assert_eq!(
        Some(&Value::Array(expected)),
        symfony_config.get(&Key::from("controllers"))
    );

    let metadata2 = reader.read_package_metadata("@fake-vendor/ux-package2");
    assert!(metadata2.is_ok());
}

#[rstest]
fn testExceptionIsThrownIfPackageCannotBeFound(fixtures: PathBuf) {
    let reader = UxPackageReader::new(&fixtures);

    let error = reader
        .read_package_metadata("@fake-vendor/ux-package3")
        .unwrap_err();
    assert_eq!("RuntimeException", error.class());
    assert_eq!(
        "Could not find package \"fake-vendor/ux-package3\" referred to from controllers.json.",
        error.message()
    );
}
