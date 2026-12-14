//! Replays `data/kernel.json` (`scripts/record.sh translator-kernel`):
//! upstream's `tests/Kernel/*AppKernel.php`, built by PHP in the test
//! environment with debug, on the install `composer install` gives in
//! symfony/ux-translator (`oracle/translator-kernel/composer.json`). Each
//! kernel here builds and compiles its container on the class registry
//! PHP's autoloader gave (every class PHP declared), and the compiled
//! container must dump to the same XML.
//!
//! Upstream: symfony/ux-translator tests/Kernel/FrameworkAppKernel.php

use rstest::rstest;
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_http_kernel::kernel::KernelMethods as _;
use symfony_ux_translator::dependency_injection::ux_translator_extension;
use symfony_ux_translator::ux_translator_bundle::DIR;

use crate::test_kernel::{DATA, PHP_PROJECT_DIR, ROOT, Use, Which, kernel};

#[rstest]
#[case::empty(Which::Empty)]
#[case::framework(Which::Framework)]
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
    // test fixtures' translations are, and this crate's assets from its
    // own directory.
    let xml = xml
        .to_string_lossy()
        .replace(
            ux_translator_extension::ASSETS_DIST,
            "ROOT/project/src/DependencyInjection/../../assets/dist",
        )
        .replace(&format!("vendor://{DIR}"), "ROOT/project")
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");
    let xml = relative_cache_vary(&xml);

    let expected = DATA["containers"][which.name()]
        .as_str()
        .expect("container");
    if xml != expected {
        let diff = diff_lines(expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
}

/// The translator's `cache_vary` directories relative to the project
/// directory, as PHP gives them: PHP strips the project directory from
/// the directories under it (`tests/Fixtures/translations`, and the
/// bundle's `translations`, since the bundle is the root package), and
/// those directories are under `vendor://` here.
fn relative_cache_vary(xml: &str) -> String {
    const KEY: &str = "<argument key=\"cache_vary\" type=\"collection\">";
    let Some(start) = xml.find(KEY) else {
        return xml.to_owned();
    };
    let end = xml[start..]
        .find("</argument>\n        </argument>")
        .map_or(xml.len(), |end| start + end);
    format!(
        "{}{}{}",
        &xml[..start],
        xml[start..end].replace("<argument>ROOT/project/", "<argument>"),
        &xml[end..]
    )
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
