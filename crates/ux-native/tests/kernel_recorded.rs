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
use symfony_dependency_injection::kernel::KernelInterface;
use symfony_finder::fs::realpath;
use symfony_http_kernel::kernel::KernelMethods;

use crate::navigation_kernel;
use crate::test_kernel::{DATA, PHP_PROJECT_DIR, ROOT, Use, kernel, one_at_a_time};

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    let _one = one_at_a_time();
    let kernel = kernel(Use::Compile, "test").unwrap();
    assert_same_container(&*kernel, "container", PHP_PROJECT_DIR);
}

/// The kernel of `NavigationTest`: the services of the session and of the
/// controllers' arguments too.
#[test]
fn the_compiled_navigation_container_is_the_one_php_compiles() {
    let _one = one_at_a_time();
    let kernel = navigation_kernel::kernel(Use::Compile, "test", true).unwrap();
    assert_same_container(
        &*kernel,
        "navigation_container",
        navigation_kernel::PHP_PROJECT_DIR,
    );
}

/// Builds and compiles the container of `kernel`, whose project directory
/// is `project_dir`, and compares its XML with the recorded one.
fn assert_same_container<K: KernelMethods + KernelInterface>(
    kernel: &K,
    recorded: &str,
    project_dir: &str,
) {
    // The kernel writes `var/` in PHP's project directory: removed after
    // the test, unless it was there before.
    let made_project_dir = !Path::new(project_dir).exists();
    fs::create_dir_all(project_dir).unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap().unwrap();
    let xml = {
        let mut container = container.lock().unwrap();
        container.compile(false).unwrap();
        let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
        drop(container);
        xml
    };
    let expected = DATA[recorded].as_str().expect("container");
    let xml = with_php_project_dir(&xml.to_string_lossy(), expected, project_dir)
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    if made_project_dir {
        let _ = fs::remove_dir_all(project_dir);
    }

    if xml != expected {
        let diff = diff_lines(expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
}

/// The dumped XML with PHP's project directory. On Windows the kernel's
/// `realpath()` gives [`PHP_PROJECT_DIR`] a drive, and the cache pools'
/// namespaces hash the directory: the drive is removed, and the namespaces
/// are PHP's.
fn with_php_project_dir(xml: &str, expected: &str, project_dir: &str) -> String {
    if !cfg!(windows) {
        return xml.to_owned();
    }
    let real = realpath(project_dir.as_bytes()).expect("the project directory");
    let xml = xml.replace(String::from_utf8_lossy(&real).as_ref(), project_dir);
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
