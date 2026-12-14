//! Replays `data/kernel.json` (`scripts/record.sh map-kernel`):
//! upstream's `tests/Kernel/*AppKernel.php`, built by PHP in the test
//! environment with debug, on the install `composer install` gives in
//! symfony/ux-dropzone (`oracle/map-kernel/composer.json`). Each
//! kernel here builds and compiles its container on the class registry
//! PHP's autoloader gave (every class PHP declared), and the compiled
//! container must dump to the same XML.
//!
//! Upstream: symfony/ux-map tests/Kernel/TwigAppKernel.php

use rstest::rstest;
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_http_kernel::kernel::KernelMethods as _;
use symfony_stimulus_bundle::dependency_injection::stimulus_extension;
use symfony_ux_map::ux_map_bundle::{ASSETS_DIST, DIR};

use crate::test_kernel::{DATA, PHP_PROJECT_DIR, ROOT, Use, Which, kernel};

#[rstest]
#[case::framework(Which::Framework)]
#[case::twig(Which::Twig)]
#[case::twig_component(Which::TwigComponent)]
fn the_compiled_container_is_the_one_php_compiles(#[case] which: Which) {
    let kernel = kernel(which, Use::Compile);
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let xml = {
        let mut container = container.lock().unwrap();
        container.compile(false).unwrap();
        let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
        drop(container);
        xml
    };
    // The port reads the packages' own files from `vendor://`, where the
    // package's templates (and the test kernel's) are, and this crate's
    // assets from its own directory.
    let xml = xml
        .to_string_lossy()
        .replace(ASSETS_DIST, "ROOT/project/src/../assets/dist")
        .replace(
            stimulus_extension::ASSETS_DIST,
            "ROOT/vendor/symfony/stimulus-bundle/src/DependencyInjection/../../assets/dist",
        )
        .replace(&format!("vendor://{DIR}"), "ROOT/project")
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    let expected = DATA["containers"][which.name()]
        .as_str()
        .expect("container");
    if xml != expected {
        let diff = diff_lines(expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
}

/// The lines only one side has, `-` for PHP's and `+` for ours (first 80).
fn diff_lines(expected: &str, actual: &str) -> Vec<String> {
    let expected: Vec<&str> = expected.lines().collect();
    let actual: Vec<&str> = actual.lines().collect();
    let mut out = Vec::new();
    for line in &expected {
        if !actual.contains(line) {
            out.push(format!("- {line}"));
        }
    }
    for line in &actual {
        if !expected.contains(line) {
            out.push(format!("+ {line}"));
        }
    }
    out.truncate(80);
    out
}
