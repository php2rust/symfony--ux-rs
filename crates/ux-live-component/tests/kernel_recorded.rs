//! Replays `data/kernel.json` (`scripts/record.sh live-component-kernel`):
//! upstream's `tests/Fixtures/Kernel.php` (reduced), built by PHP in the test
//! environment with debug, on the install `composer install` gives in
//! symfony/ux-live-component (`oracle/live-kernel/composer.json`). The kernel here
//! builds and compiles its container on the class registry PHP's
//! autoloader gave (every class PHP declared), and the compiled container
//! must dump to the same XML.
//!
//! Upstream: symfony/ux-live-component tests/Fixtures/Kernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares the class registry (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex};

use symfony_dependency_injection::dumper::XmlDumper;
use symfony_dependency_injection::kernel::AbstractKernel;
use symfony_dotenv::Globals;
use symfony_framework_bundle::kernel::MicroKernel;
use symfony_http_kernel::kernel::{Kernel, KernelMethods as _};
use symfony_stimulus_bundle::dependency_injection::stimulus_extension;
use symfony_ux_live_component::dependency_injection::live_component_extension;

use crate::test_kernel::{
    DATA, PHP_PROJECT_DIR, ROOT, TestKernel, classes, install, one_at_a_time, project_dir,
};

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    let _one = one_at_a_time();
    install();
    project_dir();

    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(MicroKernel::new(TestKernel {
            classes: Arc::new(classes()),
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let xml = {
        let mut container = container.lock().unwrap();
        container.compile(false).unwrap();
        let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
        drop(container);
        xml
    };
    // The port reads the packages' own files from `vendor://`, and their
    // built JavaScript from the crates' copies of `assets/dist`.
    let xml = xml
        .to_string_lossy()
        .replace(
            stimulus_extension::ASSETS_DIST,
            "ROOT/vendor/symfony/stimulus-bundle/src/DependencyInjection/../../assets/dist",
        )
        .replace(
            live_component_extension::ASSETS_DIST,
            "ROOT/project/src/DependencyInjection/../../assets/dist",
        )
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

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
