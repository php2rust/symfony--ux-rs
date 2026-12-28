//! tests/Unit/IconCacheWarmerTest.php: names and assertions are
//! PHPUnit's. The anonymous registry and finder of
//! `testWarmUpIgnoresFailures` are the types below.
//!
//! Upstream: symfony/ux-icons tests/Unit/IconCacheWarmerTest.php

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::{env, fs};

use php_value::value::new_object;
use php_value::{PhpArray, Value, php_array};
use psr_cache::CacheItemPoolInterface;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_cache_contracts::CacheInterface;
use symfony_http_client::{MockHttpClient, ResponseFactory};
use symfony_ux_icons::exception::Error;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_cache_warmer::IconCacheWarmer;
use symfony_ux_icons::icon_factory::IconFactory;
use symfony_ux_icons::icon_finder_interface::{IconFinderInterface, IconNames};
use symfony_ux_icons::icon_registry_interface::IconRegistryInterface;
use symfony_ux_icons::iconify::Iconify;
use symfony_ux_icons::registry::cache_icon_registry::CacheIconRegistry;
use symfony_ux_icons::registry::chain_icon_registry::ChainIconRegistry;
use symfony_ux_icons::registry::iconify_on_demand_registry::IconifyOnDemandRegistry;
use symfony_ux_icons::registry::local_svg_icon_registry::LocalSvgIconRegistry;
use tempfile::TempDir;

use crate::cache_icon_registry_test::cached_inner_svg;
use crate::iconify_test::{json, mock_client, returned};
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

/// An on-demand registry on `https://example.com`.
fn on_demand(client: MockHttpClient) -> IconifyOnDemandRegistry<ArrayAdapter, MockHttpClient> {
    IconifyOnDemandRegistry::new(
        Iconify::new(
            ArrayAdapter::new(),
            IconFactory::new(),
            "https://example.com",
            Some(client),
            None,
        ),
        HashMap::new(),
    )
}

#[rstest]
fn testWarmPrefetchesOnlyTheIconsTheLocalDirectoryCannotServe() {
    static REQUESTED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static ON_DEMAND: LazyLock<IconifyOnDemandRegistry<ArrayAdapter, MockHttpClient>> =
        LazyLock::new(|| {
            on_demand(MockHttpClient::with_factory(ResponseFactory::callback(
                |_, url, _| {
                    let url = String::from_utf8_lossy(url).into_owned();
                    if url.contains("/collections") {
                        return Ok(returned(php_array!["lucide" => php_array!["height" => 24]]));
                    }

                    let name = url.split("icons=").nth(1).unwrap().to_owned();
                    let body = php_array!["body" => "<path d=\"M0 0\"/>", "height" => 24];
                    let mut icons = PhpArray::new();
                    icons.insert(name.as_str(), Value::Array(body));
                    REQUESTED.lock().unwrap().push(name);
                    Ok(returned(php_array!["icons" => icons]))
                },
            )))
        });
    let icon_dir = TempDir::with_prefix("ux-icons-warmer-prefetch-").unwrap();
    fs::create_dir(icon_dir.path().join("lucide")).unwrap();
    fs::write(
        icon_dir.path().join("lucide/local.svg"),
        r#"<svg viewBox="0 0 24 24"><path d="M0 0"/></svg>"#,
    )
    .unwrap();
    let local = LocalSvgIconRegistry::new(
        IconFactory::new(),
        icon_dir.path().to_string_lossy(),
        Vec::new(),
    );
    let registry = CacheIconRegistry::new(
        ChainIconRegistry::new(vec![Box::new(local.clone()), Box::new(&*ON_DEMAND)]),
        ArrayAdapter::new(),
    );
    let finder = InMemoryIconFinder::new(&["lucide:local", "lucide:remote"]);

    let mut warmed = Vec::new();
    IconCacheWarmer::new(registry, finder)
        .with_prefetch(Box::new(&*ON_DEMAND), Some(local))
        .warm(|name, _| warmed.push(name.to_owned()), |_, _| {})
        .unwrap();

    assert_eq!(vec!["remote"], *REQUESTED.lock().unwrap());
    assert_eq!(vec!["lucide:local", "lucide:remote"], warmed);
}

/// The anonymous `IconFinderInterface` of the test below.
struct YieldsThenFails;

impl IconFinderInterface for YieldsThenFails {
    fn icons(&self) -> IconNames<'_> {
        Box::new(
            [
                Ok("foo".to_owned()),
                Err(Error::Runtime("The database is not reachable.".to_owned())),
            ]
            .into_iter(),
        )
    }
}

#[rstest]
fn testWarmStillWarmsWhatTheFinderYieldedBeforeFailing() {
    let cache = ArrayAdapter::new();
    let registry = CacheIconRegistry::new(
        InMemoryIconRegistry::new(vec![("foo", icon(r#"<path d="foo"/>"#))]),
        cache.clone(),
    );
    let on_demand = on_demand(mock_client(vec![json(PhpArray::new(), PhpArray::new())]));

    let error = IconCacheWarmer::new(registry, YieldsThenFails)
        .with_prefetch(Box::new(on_demand), None)
        .warm(|_, _| {}, |_, _| {})
        .unwrap_err();

    assert_eq!("The database is not reachable.", error.message());
    assert_eq!(cached_inner_svg(&cache, "foo"), r#"<path d="foo"/>"#);
}
