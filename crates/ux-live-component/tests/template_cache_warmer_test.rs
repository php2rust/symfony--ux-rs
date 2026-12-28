//! TemplateCacheWarmerTest.php at symfony/ux-live-component v3.9.1. Names
//! and assertions are PHPUnit's. `setUp()` is the `warmer` fixture; each
//! test has its own cache directory, as Rust runs tests in parallel (PHP
//! uses `sys_get_temp_dir()`).
//!
//! Upstream: symfony/ux-live-component tests/Unit/Twig/TemplateCacheWarmerTest.php

use std::path::{Path, PathBuf};
use std::{env, fs, process};

use php_value::{Value, php_array};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use rstest::{fixture, rstest};
use symfony_cache::{NullAdapter, PhpArrayAdapter};
use symfony_ux_live_component::twig::TemplateCacheWarmer;

/// The test's state: `$cacheDir`, `$cacheFile` and
/// `$templateCacheWarmer`. The directory is removed on drop.
struct SetUp {
    cache_dir: PathBuf,
    cache_file: PathBuf,
    template_cache_warmer: TemplateCacheWarmer,
}

impl SetUp {
    fn cache_dir(&self) -> &str {
        self.cache_dir.to_str().unwrap()
    }

    fn cache_file(&self) -> &str {
        self.cache_file.to_str().unwrap()
    }
}

impl Drop for SetUp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.cache_dir);
    }
}

fn templates(names: &'static [&'static str]) -> impl Fn() -> Vec<String> + Send + Sync {
    move || names.iter().map(ToString::to_string).collect()
}

/// `setUp()`.
#[fixture]
fn warmer(#[default("warmer")] name: &str) -> SetUp {
    let cache_dir = env::temp_dir().join(format!(
        "ux-live-template-cache-warmer-{name}-{}",
        process::id()
    ));
    let _ = fs::remove_dir_all(&cache_dir);
    fs::create_dir_all(&cache_dir).unwrap();
    let cache_file = cache_dir.join("cache_file");
    SetUp {
        cache_dir,
        cache_file,
        template_cache_warmer: TemplateCacheWarmer::new(
            templates(&["template1", "template2"]),
            "cache_file",
            "secret",
        ),
    }
}

fn xxh128(data: &str) -> String {
    format!("{:032x}", twox_hash::XxHash3_128::oneshot(data.as_bytes()))
}

#[rstest]
fn testWarmUpCreatesCacheFile(#[with("testWarmUpCreatesCacheFile")] warmer: SetUp) {
    assert!(!Path::new(warmer.cache_file()).exists());

    warmer
        .template_cache_warmer
        .warm_up(warmer.cache_dir(), None)
        .unwrap();

    assert!(Path::new(warmer.cache_file()).exists());
}

#[rstest]
fn testWarmUpCreatesCorrectCacheContent(
    #[with("testWarmUpCreatesCorrectCacheContent")] warmer: SetUp,
) {
    warmer
        .template_cache_warmer
        .warm_up(warmer.cache_dir(), None)
        .unwrap();
    let adapter = PhpArrayAdapter::new(warmer.cache_file(), NullAdapter::new());
    let item = adapter.get_item(b"map").unwrap();

    let expected = Value::Array(php_array![
        xxh128("template1secret") => "template1",
        xxh128("template2secret") => "template2",
    ]);
    assert!(item.get().identical(&expected));
}

#[rstest]
fn testWarmUpWritesTheObscuredNameOfEachTemplate(
    #[with("testWarmUpWritesTheObscuredNameOfEachTemplate")] warmer: SetUp,
) {
    warmer
        .template_cache_warmer
        .warm_up(warmer.cache_dir(), None)
        .unwrap();
    let adapter = PhpArrayAdapter::new(warmer.cache_file(), NullAdapter::new());

    let obscured_names = adapter.get_item(b"obscured_names").unwrap().get();

    let expected = Value::Array(php_array![
        "template1" => xxh128("template1secret"),
        "template2" => xxh128("template2secret"),
    ]);
    assert!(obscured_names.identical(&expected));
}

#[rstest]
fn testWarmUpCreatesReproductibleTemplateMap(
    #[with("testWarmUpCreatesReproductibleTemplateMap")] warmer: SetUp,
) {
    warmer
        .template_cache_warmer
        .warm_up(warmer.cache_dir(), None)
        .unwrap();
    let adapter = PhpArrayAdapter::new(warmer.cache_file(), NullAdapter::new());
    let map1 = adapter.get_item(b"map").unwrap().get();

    warmer
        .template_cache_warmer
        .warm_up(warmer.cache_dir(), None)
        .unwrap();
    let adapter = PhpArrayAdapter::new(warmer.cache_file(), NullAdapter::new());
    let map2 = adapter.get_item(b"map").unwrap().get();

    assert!(map1.identical(&map2));
}

#[rstest]
fn testWarmUpCreatesTemplateMapIndependentOfTemplateOrder(
    #[with("testWarmUpCreatesTemplateMapIndependentOfTemplateOrder")] warmer: SetUp,
) {
    warmer
        .template_cache_warmer
        .warm_up(warmer.cache_dir(), None)
        .unwrap();
    let expected = fs::read(warmer.cache_file()).unwrap();

    TemplateCacheWarmer::new(
        templates(&["template2", "template1"]),
        "cache_file",
        "secret",
    )
    .warm_up(warmer.cache_dir(), None)
    .unwrap();

    assert_eq!(expected, fs::read(warmer.cache_file()).unwrap());
}
