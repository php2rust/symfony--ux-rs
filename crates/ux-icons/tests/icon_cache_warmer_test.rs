//! tests/Unit/IconCacheWarmerTest.php: names and assertions are
//! PHPUnit's. The anonymous registry and finder of
//! `testWarmUpIgnoresFailures` are the types below.
//!
//! Upstream: symfony/ux-icons tests/Unit/IconCacheWarmerTest.php

use std::env;

use php_value::value::new_object;
use php_value::{PhpArray, Value};
use psr_cache::CacheItemPoolInterface;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_cache_contracts::CacheInterface;
use symfony_ux_icons::exception::Error;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_cache_warmer::IconCacheWarmer;
use symfony_ux_icons::icon_finder_interface::{IconFinderInterface, IconNames};
use symfony_ux_icons::icon_registry_interface::IconRegistryInterface;
use symfony_ux_icons::registry::cache_icon_registry::CacheIconRegistry;

use crate::cache_icon_registry_test::cached_inner_svg;
use crate::util::{InMemoryIconFinder, InMemoryIconRegistry};

fn icon(inner_svg: &str) -> Icon {
    Icon::new(inner_svg, PhpArray::new())
}

/// `sys_get_temp_dir()`.
fn sys_get_temp_dir() -> String {
    env::temp_dir().to_string_lossy().into_owned()
}

#[rstest]
fn testIsOptional() {
    let warmer = IconCacheWarmer::new(
        CacheIconRegistry::new(InMemoryIconRegistry::default(), ArrayAdapter::new()),
        InMemoryIconFinder::default(),
    );

    assert!(warmer.is_optional());
}

#[rstest]
fn testWarmUpCachesFoundIcons() {
    let cache = ArrayAdapter::new();
    let registry = InMemoryIconRegistry::new(vec![
        ("foo", icon(r#"<path d="foo"/>"#)),
        ("bar:baz", icon(r#"<path d="baz"/>"#)),
    ]);
    let warmer = IconCacheWarmer::new(
        CacheIconRegistry::new(registry, cache.clone()),
        InMemoryIconFinder::new(&["foo", "bar:baz", "not:found"]),
    );

    assert_eq!(
        warmer.warm_up(&sys_get_temp_dir(), None),
        Vec::<String>::new()
    );

    assert_eq!(cached_inner_svg(&cache, "foo"), r#"<path d="foo"/>"#);
    assert_eq!(cached_inner_svg(&cache, "bar--baz"), r#"<path d="baz"/>"#);
    assert!(!cache.has_item(b"not--found").unwrap());
}

#[rstest]
fn testWarmUpKeepsCachedIcons() {
    let cache = ArrayAdapter::new();
    cache
        .get(
            b"foo",
            &mut |_, _| Ok(Value::Object(new_object(icon(r#"<path d="cached"/>"#)))),
            None,
            &mut PhpArray::new(),
        )
        .unwrap();
    let registry = InMemoryIconRegistry::new(vec![("foo", icon(r#"<path d="fresh"/>"#))]);
    let warmer = IconCacheWarmer::new(
        CacheIconRegistry::new(registry, cache.clone()),
        InMemoryIconFinder::new(&["foo"]),
    );

    let _ = warmer.warm_up(&sys_get_temp_dir(), None);

    assert_eq!(cached_inner_svg(&cache, "foo"), r#"<path d="cached"/>"#);
}

/// The anonymous `IconRegistryInterface` of `testWarmUpIgnoresFailures`.
struct FailingRegistry;

impl IconRegistryInterface for FailingRegistry {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        match name {
            "foo" => Ok(icon(r#"<path d="foo"/>"#)),
            _ => Err(Error::Runtime(format!(
                "The icon file \"{name}.svg\" does not contain a valid SVG."
            ))),
        }
    }
}

/// The anonymous `IconFinderInterface` of `testWarmUpIgnoresFailures`.
struct FailingFinder;

impl IconFinderInterface for FailingFinder {
    fn icons(&self) -> IconNames<'_> {
        Box::new(
            [
                Ok("broken".to_owned()),
                Ok("foo".to_owned()),
                Err(Error::Runtime("The database is not reachable.".to_owned())),
            ]
            .into_iter(),
        )
    }
}

#[rstest]
fn testWarmUpIgnoresFailures() {
    let cache = ArrayAdapter::new();
    let warmer = IconCacheWarmer::new(
        CacheIconRegistry::new(FailingRegistry, cache.clone()),
        FailingFinder,
    );

    assert_eq!(
        warmer.warm_up(&sys_get_temp_dir(), None),
        Vec::<String>::new()
    );

    assert!(cache.has_item(b"foo").unwrap());
    assert!(!cache.has_item(b"broken").unwrap());
}
