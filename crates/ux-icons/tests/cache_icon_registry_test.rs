//! tests/Unit/Registry/CacheIconRegistryTest.php: names and assertions
//! are PHPUnit's. `assertSame()` on icons compares them (an `Icon` is an
//! immutable value); `TraceableAdapter::getCalls()` is a counting pool.
//!
//! Upstream: symfony/ux-icons tests/Unit/Registry/CacheIconRegistryTest.php

use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::value::new_object;
use php_value::{PhpArray, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use rstest::rstest;
use symfony_cache::{ArrayAdapter, CacheItem};
use symfony_cache_contracts::{CacheInterface, Callback};
use symfony_ux_icons::exception::Error;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_registry_interface::IconRegistryInterface;
use symfony_ux_icons::registry::cache_icon_registry::CacheIconRegistry;

use crate::util::InMemoryIconRegistry;

fn icon(inner_svg: &str) -> Icon {
    Icon::new(inner_svg, PhpArray::new())
}

/// The inner SVG of the icon the pool holds under `key`.
pub fn cached_inner_svg(cache: &ArrayAdapter, key: &str) -> String {
    let Value::Object(o) = cache.get_item(key.as_bytes()).unwrap().get() else {
        panic!("not an object");
    };
    o.downcast_ref::<Icon>().unwrap().inner_svg().to_owned()
}

/// `TraceableAdapter`: an `ArrayAdapter` that counts the calls.
#[derive(Debug, Default)]
struct TraceableAdapter {
    pool: ArrayAdapter,
    calls: AtomicUsize,
}

impl CacheInterface for TraceableAdapter {
    type Item = CacheItem;

    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.pool.get(key, callback, beta, metadata)
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.pool.delete(key)
    }
}

/// `provideInvalidNames()`.
#[rstest]
#[case::underscore_in_prefix("foo_bar:baz")]
#[case::underscore_in_name("foo:bar_baz")]
#[case::underscore_in_prefix_and_name("foo_bar:baz_qux")]
#[case::uppercase_prefix("FOO:bar")]
fn testInvalidNameIsRejectedEvenIfInnerRegistryHasIt(#[case] name: &str) {
    let inner = InMemoryIconRegistry::new(vec![(name, icon(r#"<path d="M0 0h24v24H0z"/>"#))]);
    let registry = CacheIconRegistry::new(inner, ArrayAdapter::new());

    let error = registry.get(name).unwrap_err();

    assert!(matches!(error, Error::IconNotFound(_)));
    assert_eq!(
        error.message(),
        format!("The icon name \"{name}\" is not valid.")
    );
}

#[rstest]
fn testValidNameIsResolvedAndCached() {
    let icon = icon(r#"<path d="M0 0h24v24H0z"/>"#);
    let cache = ArrayAdapter::new();
    let registry = CacheIconRegistry::new(
        InMemoryIconRegistry::new(vec![("foo-bar:baz", icon.clone())]),
        cache.clone(),
    );

    assert_eq!(
        registry.get("foo-bar:baz").unwrap().inner_svg(),
        icon.inner_svg()
    );
    assert!(cache.has_item(b"foo-bar--baz").unwrap());
    assert_eq!(
        registry.get("foo-bar:baz").unwrap().inner_svg(),
        icon.inner_svg()
    );
}

#[rstest]
fn testIconIsFetchedFromTheCacheOnlyOnce() {
    let registry = CacheIconRegistry::new(
        InMemoryIconRegistry::new(vec![("foo-bar:baz", icon(r#"<path d="M0 0h24v24H0z"/>"#))]),
        TraceableAdapter::default(),
    );

    let icon = registry.get("foo-bar:baz").unwrap();

    assert_eq!(icon, registry.get("foo-bar:baz").unwrap());
    assert_eq!(registry.cache().calls.load(Ordering::SeqCst), 1);
}

#[rstest]
fn testRefreshBypassesAndUpdatesTheFetchedIcon() {
    let inner = InMemoryIconRegistry::new(vec![("foo-bar:baz", icon(r#"<path d="old"/>"#))]);
    let registry = CacheIconRegistry::new(inner, ArrayAdapter::new());
    registry.get("foo-bar:baz").unwrap();

    registry
        .inner()
        .set("foo-bar:baz", icon(r#"<path d="new"/>"#));

    assert_eq!(
        registry
            .get_with_refresh("foo-bar:baz", true)
            .unwrap()
            .inner_svg(),
        r#"<path d="new"/>"#
    );
    assert_eq!(
        registry.get("foo-bar:baz").unwrap().inner_svg(),
        r#"<path d="new"/>"#
    );
}

#[rstest]
fn testResetForgetsFetchedIcons() {
    let cache = ArrayAdapter::new();
    let registry = CacheIconRegistry::new(
        InMemoryIconRegistry::new(vec![("foo-bar:baz", icon(r#"<path d="old"/>"#))]),
        cache.clone(),
    );
    registry.get("foo-bar:baz").unwrap();

    cache
        .get(
            b"foo-bar--baz",
            &mut |_, _| Ok(Value::Object(new_object(icon(r#"<path d="new"/>"#)))),
            Some(f64::INFINITY),
            &mut PhpArray::new(),
        )
        .unwrap();

    assert_eq!(
        registry.get("foo-bar:baz").unwrap().inner_svg(),
        r#"<path d="old"/>"#
    );

    registry.reset().unwrap();

    assert_eq!(
        registry.get("foo-bar:baz").unwrap().inner_svg(),
        r#"<path d="new"/>"#
    );
}
