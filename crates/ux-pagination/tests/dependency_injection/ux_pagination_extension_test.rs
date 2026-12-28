//! Port of tests/DependencyInjection/UXPaginationExtensionTest.php.
//!
//! The test's classes (`TestPaginationAdapter`, `PriorityTestSource`,
//! `NamedPaginatorConsumer`, `TaggedTestPaginationAdapter` and
//! `DefaultPriorityTestPaginationAdapter`) are Rust types, declared to the
//! container's class registry as PHP's autoloader knows them.
//!
//! `testLoadRegistersDoctrineOrmAdapter` and
//! `testLoadRegistersDoctrineDbalAdapter` run with the `doctrine-orm` and
//! `doctrine-dbal` features (upstream skips them when Doctrine is not
//! installed).
//!
//! Upstream: symfony/ux-pagination tests/DependencyInjection/UXPaginationExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters are shared services (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex};

use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpObject, Value, php_array};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::{ContainerBuilder, Definition};
use symfony_ux_pagination::Result;
use symfony_ux_pagination::adapter::{
    OFFSET_ADAPTER_INTERFACE, OffsetAdapterInterface, PaginationAdapterInterface,
};
use symfony_ux_pagination::dependency_injection::service_objects::{
    AdapterObject, PaginatorObject,
};
use symfony_ux_pagination::pagination_interface::PaginationInterface as _;
use symfony_ux_pagination::paginator::PAGINATOR_INTERFACE;

use crate::dependency_injection::support::{
    NO_CONFIG, argument, bare_container, build, compile, create_container, get, get_extension,
    load, make_alias_public, navigation_mode, paginator,
};
use crate::support::{assoc, column, list, range};

/// `AsTaggedItem::class`.
const AS_TAGGED_ITEM: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\AsTaggedItem";

/// `TwigBundle::class`.
const TWIG_BUNDLE: &str = "Symfony\\Bundle\\TwigBundle\\TwigBundle";

/// The test classes' namespace.
const NAMESPACE: &str = "Symfony\\UX\\Pagination\\Tests\\DependencyInjection";

/// `TestPaginationAdapter::class` and the others.
fn class(name: &str) -> String {
    format!("{NAMESPACE}\\{name}")
}

/// `['TwigBundle' => TwigBundle::class]`.
fn twig_bundles() -> Value {
    Value::Array(php_array!["TwigBundle" => TWIG_BUNDLE])
}

/// `final class TestPaginationAdapter implements OffsetAdapterInterface`.
#[derive(Debug)]
struct TestPaginationAdapter;

impl PaginationAdapterInterface for TestPaginationAdapter {
    fn supports(&self, _source: &Value) -> bool {
        false
    }

    fn as_offset(&self) -> Option<&dyn OffsetAdapterInterface> {
        Some(self)
    }
}

impl OffsetAdapterInterface for TestPaginationAdapter {
    fn slice(&self, _source: &Value, _offset: i64, _limit: i64) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }

    fn count(&self, _source: &Value) -> Result<i64> {
        Ok(0)
    }
}

/// `final class PriorityTestSource`.
#[derive(Debug)]
struct PriorityTestSource;

impl PhpObject for PriorityTestSource {
    fn class(&self) -> &'static str {
        "Symfony\\UX\\Pagination\\Tests\\DependencyInjection\\PriorityTestSource"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `$source instanceof PriorityTestSource`.
fn is_priority_test_source(source: &Value) -> bool {
    source
        .as_object()
        .is_some_and(|object| object.downcast_ref::<PriorityTestSource>().is_some())
}

/// `TaggedTestPaginationAdapter` (`$value`) and
/// `DefaultPriorityTestPaginationAdapter` (`'static'`): one item, their
/// value, for a `PriorityTestSource`.
#[derive(Debug)]
struct ValueAdapter(String);

impl PaginationAdapterInterface for ValueAdapter {
    fn supports(&self, source: &Value) -> bool {
        is_priority_test_source(source)
    }

    fn as_offset(&self) -> Option<&dyn OffsetAdapterInterface> {
        Some(self)
    }
}

impl OffsetAdapterInterface for ValueAdapter {
    fn slice(&self, _source: &Value, _offset: i64, _limit: i64) -> Result<Vec<Value>> {
        Ok(vec![Value::from(self.0.as_str())])
    }

    fn count(&self, _source: &Value) -> Result<i64> {
        Ok(1)
    }
}

/// An adapter class: its interfaces and constructor.
fn adapter_class(
    name: &str,
    make: fn(&PhpArray) -> Arc<dyn PaginationAdapterInterface>,
) -> ClassMetadata {
    let class_name = class(name);
    let constructed = class_name.clone();
    ClassMetadata::class(&class_name)
        .with_interfaces(&[OFFSET_ADAPTER_INTERFACE])
        .with_constructor(move |arguments| {
            Ok(AdapterObject::value(constructed.as_str(), make(arguments)))
        })
}

/// What PHP's autoloader knows of the test's classes.
fn test_classes(registry: &mut ClassRegistry) {
    registry.add_class(adapter_class("TestPaginationAdapter", |_| {
        Arc::new(TestPaginationAdapter)
    }));
    registry.add_class(
        adapter_class("TaggedTestPaginationAdapter", |arguments| {
            let value = arguments
                .get(&Key::Int(0))
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |value| value.to_string_lossy().into_owned());
            Arc::new(ValueAdapter(value))
        })
        .with_method(
            MethodMetadata::public("__construct")
                .with_parameters(vec![ParameterMetadata::new("value", Some("string"))]),
        ),
    );
    let mut default_priority = adapter_class("DefaultPriorityTestPaginationAdapter", |_| {
        Arc::new(ValueAdapter(String::from("static")))
    });
    default_priority.attributes.push(AttributeMetadata {
        class: AS_TAGGED_ITEM.to_owned(),
        arguments: php_array!["priority" => 50],
    });
    registry.add_class(default_priority);
    registry.add_class(
        ClassMetadata::class(&class("NamedPaginatorConsumer"))
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("blogPaginator", Some(PAGINATOR_INTERFACE)),
            ]))
            .with_constructor(|arguments| {
                Ok(Value::Object(new_object(NamedPaginatorConsumer {
                    blog_paginator: arguments.get(&Key::Int(0)).cloned().unwrap_or_default(),
                })))
            }),
    );
}

/// `final class NamedPaginatorConsumer`: its `$blogPaginator`.
#[derive(Debug)]
struct NamedPaginatorConsumer {
    blog_paginator: Value,
}

impl PhpObject for NamedPaginatorConsumer {
    fn class(&self) -> &'static str {
        "Symfony\\UX\\Pagination\\Tests\\DependencyInjection\\NamedPaginatorConsumer"
    }

    fn properties(&self) -> PhpArray {
        php_array!["blogPaginator" => self.blog_paginator.clone()]
    }
}

/// `createContainer()` whose registry also knows the test's classes.
fn create_test_container() -> ContainerBuilder {
    let mut container = bare_container(test_classes);
    container
        .set_parameter("kernel.secret", Value::from("kernel-secret"))
        .unwrap();
    container
}

/// `createContainerWithAdapters($adapters)`: each adapter is
/// `(id, class, arguments, priority)`.
fn create_container_with_adapters(
    adapters: &[(&str, &str, PhpArray, Option<i64>)],
) -> Arc<Mutex<ContainerBuilder>> {
    let mut container = create_test_container();
    build(&mut container);
    load(NO_CONFIG, &mut container);

    for (id, name, arguments, priority) in adapters {
        let definition: Definition = container.register(id, Some(&class(name))).unwrap();
        definition.set_arguments(arguments.clone());
        match priority {
            None => {
                definition.set_autoconfigured(true);
            }
            Some(priority) => {
                definition.add_tag("ux_pagination.adapter", php_array!["priority" => *priority]);
            }
        }
    }

    make_alias_public(&container, PAGINATOR_INTERFACE);
    compile(container)
}

/// `$paginator->paginate(new PriorityTestSource())->getItems()`.
fn priority_items(container: &Arc<Mutex<ContainerBuilder>>) -> Vec<Value> {
    let paginator = paginator(container, PAGINATOR_INTERFACE);
    paginator
        .paginate(Value::Object(new_object(PriorityTestSource)), None, None)
        .unwrap()
        .get_items()
        .unwrap()
}

#[test]
fn testLoadInjectsDefaultConfigurationWithoutExposingParameters() {
    let mut container = create_container();
    load(NO_CONFIG, &mut container);

    for (parameter, _) in container.get_parameter_bag().all().iter() {
        let parameter = String::from_utf8_lossy(&parameter.bytes()).into_owned();
        assert!(
            !parameter.starts_with("ux_pagination."),
            "Parameter \"{parameter}\" should not be exposed."
        );
    }

    let paginator = "ux_pagination.paginator";
    assert!(Value::from(20).identical(&argument(&container, paginator, "$defaultPerPage")));
    assert!(Value::from(100_000).identical(&argument(&container, paginator, "$defaultMaxOffset")));
    assert!(Value::from("page").identical(&argument(&container, paginator, "$defaultPageParam")));
    assert!(Value::from("cursor").identical(&argument(
        &container,
        paginator,
        "$defaultCursorParam"
    )));
    assert!(navigation_mode("Sliding").identical(&argument(
        &container,
        paginator,
        "$defaultNavigationMode"
    )));
    assert!(Value::from(5).identical(&argument(&container, paginator, "$defaultNavigationSize")));

    let cursor_secret = argument(&container, "ux_pagination.cursor_codec", "$secret");
    assert!(Value::from("%kernel.secret%").identical(&cursor_secret));
}

#[test]
fn testLoadInjectsCustomConfiguration() {
    let mut container = create_container();
    container
        .set_parameter("kernel.bundles", twig_bundles())
        .unwrap();
    load(
        &[php_array![
            "items_per_page" => 50,
            "max_offset" => 250_000,
            "page_parameter" => "p",
            "cursor_parameter" => "after",
            "navigation" => php_array!["mode" => "fixed", "size" => 9],
            "theme" => "@UXPagination/theme/tailwind.html.twig",
            "cursor" => php_array!["secret" => "pagination-secret"],
        ]],
        &mut container,
    );

    let paginator = "ux_pagination.paginator";
    assert!(Value::from(50).identical(&argument(&container, paginator, "$defaultPerPage")));
    assert!(Value::from(250_000).identical(&argument(&container, paginator, "$defaultMaxOffset")));
    assert!(Value::from("p").identical(&argument(&container, paginator, "$defaultPageParam")));
    assert!(Value::from("after").identical(&argument(
        &container,
        paginator,
        "$defaultCursorParam"
    )));
    assert!(navigation_mode("Fixed").identical(&argument(
        &container,
        paginator,
        "$defaultNavigationMode"
    )));
    assert!(Value::from(9).identical(&argument(&container, paginator, "$defaultNavigationSize")));
    assert!(Value::from("pagination-secret").identical(&argument(
        &container,
        "ux_pagination.cursor_codec",
        "$secret"
    )));
    assert!(
        Value::from("@UXPagination/theme/tailwind.html.twig").identical(&argument(
            &container,
            "ux_pagination.renderer",
            "$defaultTheme"
        ))
    );
}

/// `load([['theme' => $theme]])` with `TwigBundle`: the renderer's
/// `$defaultTheme`.
fn default_theme(theme: &str) -> Value {
    let mut container = create_container();
    container
        .set_parameter("kernel.bundles", twig_bundles())
        .unwrap();
    load(&[php_array!["theme" => theme]], &mut container);
    argument(&container, "ux_pagination.renderer", "$defaultTheme")
}

#[test]
fn testLoadWithCustomThemeName() {
    assert!(
        Value::from("@App/pagination/my_theme.html.twig")
            .identical(&default_theme("@App/pagination/my_theme.html.twig"))
    );
}

#[test]
fn testLoadWithApplicationThemePath() {
    assert!(
        Value::from("pagination/application.html.twig")
            .identical(&default_theme("pagination/application.html.twig"))
    );
}

#[test]
fn testNamedPaginatorsInheritRootConfigurationAndOverrideSelectedValues() {
    let mut container = create_container();
    load(
        &[php_array![
            "items_per_page" => 30,
            "max_offset" => 200_000,
            "page_parameter" => "p",
            "cursor_parameter" => "after",
            "navigation" => php_array!["mode" => "fixed", "size" => 8],
            "paginators" => php_array![
                "blog" => php_array![
                    "items_per_page" => 12,
                    "navigation" => php_array!["size" => 7],
                ],
            ],
        ]],
        &mut container,
    );

    let id = "ux_pagination.paginator.blog";
    assert!(!container.get_definition(id).unwrap().is_public());
    assert!(Value::from(12).identical(&argument(&container, id, "$defaultPerPage")));
    assert!(Value::from(200_000).identical(&argument(&container, id, "$defaultMaxOffset")));
    assert!(Value::from("p").identical(&argument(&container, id, "$defaultPageParam")));
    assert!(Value::from("after").identical(&argument(&container, id, "$defaultCursorParam")));
    assert!(navigation_mode("Fixed").identical(&argument(
        &container,
        id,
        "$defaultNavigationMode"
    )));
    assert!(Value::from(7).identical(&argument(&container, id, "$defaultNavigationSize")));
    assert_eq!(
        "ux_pagination.paginator.blog",
        container
            .get_alias(&format!("{PAGINATOR_INTERFACE} $blogPaginator"))
            .unwrap()
            .to_string()
    );
    // Upstream expects the name of the other alias, as symfony/dependency-injection
    // gave it before 8.1.15; from there on both aliases name the service.
    assert_eq!(
        id,
        container
            .get_alias(&format!(".{PAGINATOR_INTERFACE} $blog"))
            .unwrap()
            .to_string()
    );
}

#[test]
fn testNamedPaginatorInjectionSupportsEveryPublicEntryPoint() {
    let mut container = create_test_container();
    build(&mut container);
    get_extension()
        .load(
            &[Value::from(php_array![
                "paginators" => php_array!["blog" => php_array!["items_per_page" => 2]],
            ])],
            &mut container,
        )
        .unwrap();
    let consumer_class = class("NamedPaginatorConsumer");
    let consumer = container
        .register(&consumer_class, Some(&consumer_class))
        .unwrap();
    consumer.set_autowired(true).set_public(true);
    let container = compile(container);

    let consumer = get(&container, &consumer_class);
    let consumer = consumer
        .as_object()
        .and_then(|object| object.downcast_ref::<NamedPaginatorConsumer>())
        .expect("a NamedPaginatorConsumer");
    let paginator = PaginatorObject::of(&consumer.blog_paginator)
        .expect("a Paginator")
        .unwrap();

    let simple = paginator.paginate(range(1, 5), None, None).unwrap();
    assert_eq!(
        vec![Value::from(1), Value::from(2)],
        simple.get_items().unwrap()
    );

    let numbered = paginator
        .query(range(1, 5))
        .unwrap()
        .paginate(None)
        .unwrap();
    assert_eq!(
        vec![Value::from(1), Value::from(2)],
        numbered.get_items().unwrap()
    );

    let items: Vec<Value> = (1..=5).map(Value::from).collect();
    let sliced = items.clone();
    let count = i64::try_from(items.len()).unwrap();
    let callbacks = paginator
        .call_from_callbacks(
            move |offset, limit| {
                let offset = usize::try_from(offset).unwrap_or_default();
                let limit = usize::try_from(limit).unwrap_or_default();
                Ok(Value::Array(PhpArray::list(
                    sliced.iter().skip(offset).take(limit).cloned(),
                )))
            },
            move || Ok(Value::from(count)),
        )
        .unwrap()
        .paginate(None)
        .unwrap();
    assert_eq!(
        vec![Value::from(1), Value::from(2)],
        callbacks.get_items().unwrap()
    );

    let source = list((1..=5).map(|id| assoc(&[("id", Value::from(id))])));
    let cursor = paginator
        .cursor(source)
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .context("blog")
        .unwrap()
        .paginate()
        .unwrap();
    let ids = column(&cursor.get_items().unwrap(), "id");
    assert_eq!(vec![Value::from(1), Value::from(2)], ids);
}

#[test]
fn testBuildingTheContainerTriggersNoDeprecation() {
    let (_container, deprecations) =
        symfony_deprecation_contracts::collect(|| create_container_with_adapters(&[]));

    assert!(deprecations.is_empty(), "{deprecations:?}");
}

#[test]
fn testAdapterAsTaggedItemPriorityControlsResolutionOrder() {
    let container = create_container_with_adapters(&[
        (
            "app.adapter.explicit",
            "TaggedTestPaginationAdapter",
            php_array!["explicit"],
            Some(10),
        ),
        (
            "app.adapter.static",
            "DefaultPriorityTestPaginationAdapter",
            PhpArray::new(),
            None,
        ),
    ]);

    assert_eq!(vec![Value::from("static")], priority_items(&container));
}

#[test]
fn testExplicitAdapterTagPriorityTakesPrecedence() {
    let container = create_container_with_adapters(&[
        (
            "app.adapter.static",
            "DefaultPriorityTestPaginationAdapter",
            PhpArray::new(),
            None,
        ),
        (
            "app.adapter.explicit",
            "TaggedTestPaginationAdapter",
            php_array!["explicit"],
            Some(100),
        ),
    ]);

    assert_eq!(vec![Value::from("explicit")], priority_items(&container));
}

#[test]
fn testEqualAdapterPrioritiesKeepRegistrationOrder() {
    let container = create_container_with_adapters(&[
        (
            "app.adapter.first",
            "TaggedTestPaginationAdapter",
            php_array!["first"],
            Some(10),
        ),
        (
            "app.adapter.second",
            "TaggedTestPaginationAdapter",
            php_array!["second"],
            Some(10),
        ),
    ]);

    assert_eq!(vec![Value::from("first")], priority_items(&container));
}

#[test]
fn testGetAlias() {
    assert_eq!("ux_pagination", get_extension().get_alias());
}

#[cfg(feature = "doctrine-orm")]
#[test]
fn testLoadRegistersDoctrineOrmAdapter() {
    let mut container = create_container();

    load(NO_CONFIG, &mut container);

    assert!(container.has_definition("ux_pagination.adapter.doctrine_orm"));
}

#[cfg(feature = "doctrine-dbal")]
#[test]
fn testLoadRegistersDoctrineDbalAdapter() {
    let mut container = create_container();

    load(NO_CONFIG, &mut container);

    assert!(container.has_definition("ux_pagination.adapter.doctrine_dbal"));
}

#[test]
fn testTwigServicesAreNotRegisteredWhenTwigBundleIsInstalledButInactive() {
    let mut container = create_container();
    container
        .set_parameter("kernel.bundles", Value::Array(PhpArray::new()))
        .unwrap();
    load(NO_CONFIG, &mut container);

    assert!(!container.has_definition("ux_pagination.twig.extension"));
    assert!(!container.has_definition("ux_pagination.renderer"));
}

#[test]
fn testTwigServicesAreRegisteredWhenTwigBundleIsActive() {
    let mut container = create_container();
    container
        .set_parameter("kernel.bundles", twig_bundles())
        .unwrap();
    load(NO_CONFIG, &mut container);

    assert!(container.has_definition("ux_pagination.twig.extension"));
    assert!(
        container
            .get_definition("ux_pagination.twig.extension")
            .unwrap()
            .is_autoconfigured()
    );
    assert!(container.has_definition("ux_pagination.renderer"));
}

#[test]
fn testCustomAdaptersAreAutoconfigured() {
    let mut container = create_test_container();
    build(&mut container);
    let adapter_class = class("TestPaginationAdapter");
    container
        .register("app.pagination_adapter", Some(&adapter_class))
        .unwrap()
        .set_autoconfigured(true)
        .set_public(true);
    container.compile(false).unwrap();

    assert!(
        Value::Array(php_array!["ux_pagination.adapter" => php_array![PhpArray::new()]]).identical(
            &Value::Array(
                container
                    .get_definition("app.pagination_adapter")
                    .unwrap()
                    .tags()
            )
        )
    );
}

#[test]
fn testMissingKernelSecretFallsBackToAnEmptyCursorSecret() {
    let mut container = bare_container(|_| {});
    load(NO_CONFIG, &mut container);

    assert!(Value::from("").identical(&argument(
        &container,
        "ux_pagination.cursor_codec",
        "$secret"
    )));
}
