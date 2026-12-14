//! Replays `data/kernel.json` (`scripts/record.sh inspector-kernel`):
//! upstream's `tests/Fixtures/InspectorKernel.php` as `InspectorTest`
//! makes it first (`'dev'`, debug, a new directory), built by PHP on the
//! install `composer install` gives in symfony/ux-inspector
//! (`oracle/inspector-kernel/composer.json`). The kernel here builds and
//! compiles its container on the class registry PHP's autoloader gave
//! (every class PHP declared), and the compiled container must dump to
//! the same XML.
//!
//! Upstream: symfony/ux-inspector tests/Fixtures/InspectorKernel.php

use symfony_dependency_injection::dumper::XmlDumper;
use symfony_http_kernel::kernel::KernelMethods as _;
use symfony_ux_inspector::ux_inspector_bundle::DIR;

use crate::inspector_kernel::{DATA, Options, ROOT, Use, kernel};
use crate::inspector_test::one_at_a_time;

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    let _one = one_at_a_time();
    let kernel = kernel(Use::Compile, "dev", true, &ROOT, Options::default()).unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let xml = {
        let mut container = container.lock().unwrap();
        container.compile(false).unwrap();
        let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
        drop(container);
        xml
    };
    // The port reads the packages' own files from `vendor://`.
    let xml = xml
        .to_string_lossy()
        .replace(&format!("vendor://{DIR}"), "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    let expected = DATA["containers"]["InspectorKernel"]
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
