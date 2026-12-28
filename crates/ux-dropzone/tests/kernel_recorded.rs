//! Replays `data/kernel.json` (`scripts/record.sh dropzone-kernel`):
//! upstream's `tests/Kernel/*AppKernel.php`, built by PHP in the test
//! environment with debug, on the install `composer install` gives in
//! symfony/ux-dropzone (`oracle/dropzone-kernel/composer.json`). Each
//! kernel here builds and compiles its container on the class registry
//! PHP's autoloader gave (every class PHP declared), and the compiled
//! container must dump to the same XML.
//!
//! Upstream: symfony/ux-dropzone tests/Kernel/TwigAppKernel.php

use rstest::rstest;
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_finder::fs::realpath;
use symfony_http_kernel::kernel::KernelMethods as _;
use symfony_ux_dropzone::dependency_injection::dropzone_extension;
use symfony_ux_dropzone::dropzone_bundle::DIR;

use crate::test_kernel::{DATA, PHP_PROJECT_DIR, ROOT, Use, Which, kernel};

#[rstest]
#[case::empty(Which::Empty)]
#[case::framework(Which::Framework)]
#[case::twig(Which::Twig)]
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
    let xml = with_php_translation_dirs(&xml.to_string_lossy(), which);
    let expected = DATA["containers"][which.name()]
        .as_str()
        .expect("container");
    // The port reads the packages' own files from `vendor://`, where the
    // package's templates (and the test kernel's) are, and this crate's
    // assets from its own directory.
    let xml = with_php_project_dir(&xml, expected)
        .replace(
            dropzone_extension::ASSETS_DIST,
            "ROOT/project/src/DependencyInjection/../../assets/dist",
        )
        .replace(&format!("vendor://{DIR}"), "ROOT/project")
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    if xml != expected {
        let diff = diff_lines(expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
}

/// The dumped XML with the directories the translator lists in PHP. The
/// port's bundles are in `vendor://`, where PHP has them in the directories
/// of `Validation` and of the project, which the translator lists too: it
/// lists the validator's directory once more, as one that does not exist,
/// and the package's own when the project's `translations` is the default
/// one. The project's directories are relative in `cache_vary`.
fn with_php_translation_dirs(xml: &str, which: Which) -> String {
    let package = format!("vendor://{DIR}/translations");
    let mut in_cache_vary = false;
    xml.split('\n')
        .filter_map(|line| {
            in_cache_vary |= line.contains("key=\"cache_vary\"");
            if line.contains("vendor://symfony/validator/translations") {
                None
            } else if line.contains(&package) {
                match which {
                    Which::Framework => None,
                    _ if in_cache_vary => Some(line.replace(&package, "translations")),
                    _ => Some(line.to_owned()),
                }
            } else {
                Some(line.to_owned())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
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
