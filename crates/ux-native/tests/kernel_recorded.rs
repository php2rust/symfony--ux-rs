//! Replays `data/kernel.json` (`scripts/record.sh native-kernel`):
//! upstream's `tests/AppKernel.php` (`new AppKernel('test')`), built by
//! PHP on the install `composer install` gives in symfony/ux-native
//! (`oracle/native-kernel/composer.json`). The kernel here builds and
//! compiles its container on the class registry PHP's autoloader gave
//! (every class PHP declared), and the compiled container must dump to
//! the same XML.
//!
//! Upstream: symfony/ux-native tests/AppKernel.php

use std::fs;
use std::path::Path;

use symfony_dependency_injection::dumper::XmlDumper;
use symfony_http_kernel::kernel::KernelMethods as _;

use crate::test_kernel::{DATA, PHP_PROJECT_DIR, ROOT, Use, kernel, one_at_a_time};

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    let _one = one_at_a_time();
    // The kernel writes `var/` in PHP's project directory: removed after
    // the test, unless it was there before.
    let made_project_dir = !Path::new(PHP_PROJECT_DIR).exists();
    let kernel = kernel(Use::Compile, "test").unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let xml = {
        let mut container = container.lock().unwrap();
        container.compile(false).unwrap();
        let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
        drop(container);
        xml
    };
    let xml = xml
        .to_string_lossy()
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    if made_project_dir {
        let _ = fs::remove_dir_all(PHP_PROJECT_DIR);
    }

    let expected = DATA["container"].as_str().expect("container");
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
