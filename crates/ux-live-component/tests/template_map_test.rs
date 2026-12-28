//! Port of tests/Unit/Twig/TemplateMapTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Twig/TemplateMapTest.php

use std::path::PathBuf;
use std::{env, fs, process};

use php_value::{PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_cache::{NullAdapter, PhpArrayAdapter};
use symfony_ux_live_component::twig::TemplateMap;

/// `$this->cacheFile`, removed on drop.
struct CacheFile(PathBuf);

impl CacheFile {
    fn warm_up(&self, values: &PhpArray) {
        PhpArrayAdapter::new(self.path(), NullAdapter::new())
            .warm_up(values)
            .unwrap();
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }

    fn map(&self) -> TemplateMap {
        TemplateMap::new(self.path()).unwrap()
    }
}

impl Drop for CacheFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// `setUp()`: the map of an older version, without the obscured names.
#[fixture]
fn cache_file(#[default("map")] name: &str) -> CacheFile {
    let file = CacheFile(env::temp_dir().join(format!(
        "ux-live-component-template-map-{name}-{}.php",
        process::id()
    )));
    file.warm_up(&php_array!["map" => php_array![
        "b3f1a7" => "components/Alert.html.twig",
        "9c2e45" => "components/Modal.html.twig",
    ]]);
    file
}

#[rstest]
fn testResolvesATemplateName(#[with("resolves")] cache_file: CacheFile) {
    assert_eq!(
        "components/Modal.html.twig",
        cache_file.map().resolve("9c2e45").unwrap()
    );
}

#[rstest]
fn testThrowsOnAnUnknownObscuredName(#[with("unknown_obscured")] cache_file: CacheFile) {
    let error = cache_file.map().resolve("nope").unwrap_err();

    assert_eq!("RuntimeException", error.class);
    assert_eq!(
        "Cannot find a template matching \"nope\". Cache may be corrupt.",
        error.message.to_string_lossy()
    );
}

#[rstest]
fn testFindsTheObscuredNameOfATemplateInAMapWarmedUpByAnOlderVersion(
    #[with("older_version")] cache_file: CacheFile,
) {
    let map = cache_file.map();

    assert_eq!(
        "b3f1a7",
        map.obscured_name("components/Alert.html.twig").unwrap()
    );
    assert_eq!(
        "9c2e45",
        map.obscured_name("components/Modal.html.twig").unwrap()
    );
}

#[rstest]
fn testReadsTheObscuredNamesTheWarmerWrote(#[with("warmer_wrote")] cache_file: CacheFile) {
    cache_file.warm_up(&php_array![
        "map" => php_array!["b3f1a7" => "components/Alert.html.twig"],
        "obscured_names" => php_array!["components/Alert.html.twig" => "from-the-warmer"],
    ]);

    assert_eq!(
        "from-the-warmer",
        cache_file
            .map()
            .obscured_name("components/Alert.html.twig")
            .unwrap()
    );
}

#[rstest]
fn testThrowsOnAnUnknownTemplateName(#[with("unknown_template")] cache_file: CacheFile) {
    let error = cache_file
        .map()
        .obscured_name("components/Unknown.html.twig")
        .unwrap_err();

    assert_eq!("RuntimeException", error.class);
    assert_eq!(
        "Cannot find a match for template \"components/Unknown.html.twig\". Cache may be corrupt.",
        error.message.to_string_lossy()
    );
}
