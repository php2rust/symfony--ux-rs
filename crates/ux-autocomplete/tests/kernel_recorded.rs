//! Replays `data/kernel.json` (`scripts/record.sh autocomplete-kernel`):
//! upstream's `tests/Fixtures/Kernel.php` without `MakerBundle`, built by
//! PHP in the test environment with debug, on the install `composer
//! install` gives in symfony/ux-autocomplete
//! (`oracle/autocomplete-kernel/composer.json`). The kernel here builds
//! and compiles its container on the class registry PHP's autoloader gave
//! (every class PHP declared), and the compiled container must dump to the
//! same XML; without forms, the compilation must throw what PHP's throws.
//!
//! Upstream: symfony/ux-autocomplete tests/Fixtures/Kernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares the class registry (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex};

use symfony_dependency_injection::dumper::XmlDumper;
use symfony_dependency_injection::kernel::AbstractKernel;
use symfony_dotenv::Globals;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::kernel::MicroKernel;
use symfony_http_kernel::kernel::{Kernel, KernelMethods as _};
use symfony_ux_autocomplete::dependency_injection::autocomplete_extension;

use crate::fixtures;
use crate::test_kernel::{
    DATA, PHP_PROJECT_DIR, ROOT, TestKernel, classes, install, one_at_a_time, project_dir,
};

/// The compiled container of the kernel, as XML with PHP's paths, or the
/// class and message of what the compilation threw.
fn compile(forms: bool) -> Result<String, (String, String)> {
    let _one = one_at_a_time();
    install();
    project_dir();
    fixtures::declare();

    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(MicroKernel::new(TestKernel {
            classes: Arc::new(classes()),
            forms,
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let mut container = container.lock().unwrap();
    container
        .compile(false)
        .map_err(|e| (e.class(), e.message()))?;
    let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
    drop(container);
    // The port reads the package's built JavaScript from the crate's copy
    // of `assets/dist`.
    let expected = DATA["containers"]["forms"].as_str().expect("container");
    Ok(with_php_project_dir(&xml.to_string_lossy(), expected)
        .replace(
            autocomplete_extension::ASSETS_DIST,
            "ROOT/project/src/DependencyInjection/../../assets/dist",
        )
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/"))
}

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    let xml = compile(true).unwrap_or_else(|(class, message)| panic!("{class}: {message}"));
    let expected = DATA["containers"]["forms"].as_str().expect("container");
    if xml != expected {
        let diff = diff_lines(expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
}

#[test]
fn without_forms_the_compilation_throws_what_php_throws() {
    let error = compile(false).expect_err("the compilation throws");
    let expected = &DATA["errors"]["no_forms"];
    assert_eq!(
        (error.0.as_str(), error.1.as_str()),
        (
            expected["class"].as_str().unwrap(),
            expected["message"].as_str().unwrap()
        )
    );
}

/// The dumped XML with PHP's project directory. On Windows the kernel's
/// `realpath()` gives [`PHP_PROJECT_DIR`] a drive, and the cache pools'
/// namespaces hash the directory: the drive is removed, and the namespaces
/// are PHP's.
fn with_php_project_dir(xml: &str, expected: &str) -> String {
    if !cfg!(windows) {
        return xml.to_owned();
    }
    let real = realpath(PHP_PROJECT_DIR.as_bytes()).expect("the project directory");
    let xml = xml.replace(String::from_utf8_lossy(&real).as_ref(), PHP_PROJECT_DIR);
    let mut recorded = expected.split('\n');
    let lines: Vec<&str> = xml
        .split('\n')
        .map(|line| match recorded.next() {
            Some(php) if is_pool_namespace(line) && is_pool_namespace(php) => php,
            _ => line,
        })
        .collect();
    lines.join("\n")
}

/// Whether the line is an argument that looks like the namespace
/// `CachePoolPass` makes: 10 characters of a Base64 hash.
fn is_pool_namespace(line: &str) -> bool {
    line.trim()
        .strip_prefix("<argument>")
        .and_then(|rest| rest.strip_suffix("</argument>"))
        .is_some_and(|argument| {
            argument.len() == 10
                && argument
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'_'))
                && !argument.bytes().all(|c| c.is_ascii_lowercase())
        })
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
