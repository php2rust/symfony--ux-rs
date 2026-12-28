//! tests/Unit/ComponentFactoryTest.php: names and assertions are
//! PHPUnit's. The mocks are a template finder that returns the values
//! the test gives in turn, an empty container and the real accessor and
//! dispatcher (the mocks of PHP are never called).
//!
//! Upstream: symfony/ux-twig-component tests/Unit/ComponentFactoryTest.php

use std::str;
use std::sync::{Arc, LazyLock, Mutex};

use php_value::datetime::{DateTime, DateTimeImmutable};
use php_value::reflection::{ClassInfo, Hooks, MethodInfo, ParameterInfo, PropertyInfo};
use php_value::{Key, Object, PhpArray, Thrown, Value, date_create, php_array};
use psr_container::{ContainerInterface, Throwable};
use rstest::rstest;
use symfony_event_dispatcher::{
    Closure, CompiledEventDispatcher, EventDispatcher, EventDispatcherInterface, Listener,
    ListenerMap,
};
use symfony_property_access::{
    Error as AccessError, PathArg, PropertyAccess, PropertyAccessorInterface,
};
use symfony_property_info::attribute::WithAccessors;
use symfony_type_info::class_table::{self, AttributeSource, ClassKind, ClassSource};
use symfony_ux_twig_component::attribute::ComponentClass;
use symfony_ux_twig_component::component_factory::{ComponentFactory, ListenerSubject};
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::component_template_finder_interface::ComponentTemplateFinderInterface;
use symfony_ux_twig_component::dependency_injection::compiler::twig_component_pass::{
    self, TaggedComponent,
};
use symfony_ux_twig_component::event::pre_mount_event::PreMountEvent;
use twig::Error;
use twig::runtime::escaper::EscaperRuntime;

use crate::fixture_components::{Fixture, Spec, arg, no_init};

/// `createMock(ComponentTemplateFinderInterface::class)`, with
/// `willReturnOnConsecutiveCalls(...)` and the names it was called with.
struct TemplateFinder {
    returns: Mutex<Vec<&'static str>>,
    calls: &'static Mutex<Vec<Vec<u8>>>,
}

impl ComponentTemplateFinderInterface for TemplateFinder {
    fn find_anonymous_component_template(&self, name: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        self.calls.lock().unwrap().push(name.to_vec());
        let mut returns = self.returns.lock().unwrap();
        Ok((!returns.is_empty()).then(|| returns.remove(0).as_bytes().to_vec()))
    }
}

/// `createMock(ContainerInterface::class)`.
struct Container;

impl ContainerInterface for Container {
    fn get(&self, _id: &[u8]) -> Result<Value, Throwable> {
        Ok(Value::Null)
    }

    fn has(&self, _id: &[u8]) -> bool {
        false
    }
}

fn calls() -> &'static Mutex<Vec<Vec<u8>>> {
    Box::leak(Box::new(Mutex::new(Vec::new())))
}

/// The values of the arguments of `ComponentFactory` that a test gives.
struct Factory {
    accessor: Box<dyn PropertyAccessorInterface>,
    dispatcher: Box<dyn EventDispatcherInterface>,
}

impl Default for Factory {
    fn default() -> Self {
        Self {
            accessor: Box::new(PropertyAccess::create_property_accessor()),
            dispatcher: Box::new(EventDispatcher::new()),
        }
    }
}

impl Factory {
    #[expect(
        clippy::disallowed_types,
        reason = "the factory shares its template finder (Arc), as PHP shares objects"
    )]
    fn create(self) -> ComponentFactory {
        ComponentFactory::new(
            Arc::new(TemplateFinder {
                returns: Mutex::new(Vec::new()),
                calls: calls(),
            }),
            Box::new(Container),
            self.accessor,
            self.dispatcher,
            PhpArray::new(),
            PhpArray::new(),
            EscaperRuntime::new(b"UTF-8"),
        )
    }
}

/// `[$name => ['key' => $name, 'template' => $template], ...]`.
fn config(components: &[(&str, &str)]) -> PhpArray {
    let mut config = PhpArray::new();
    for (name, template) in components {
        let mut entry = PhpArray::new();
        entry.insert("key", Value::from(*name));
        entry.insert("template", Value::from(*template));
        config.insert(*name, Value::Array(entry));
    }
    config
}

#[expect(
    clippy::disallowed_types,
    reason = "the factory shares its template finder (Arc), as PHP shares objects"
)]
fn factory(finder: TemplateFinder, config: PhpArray, class_map: PhpArray) -> ComponentFactory {
    ComponentFactory::new(
        Arc::new(finder),
        Box::new(Container),
        Box::new(PropertyAccess::create_property_accessor()),
        Box::new(EventDispatcher::new()),
        config,
        class_map,
        EscaperRuntime::new(b"UTF-8"),
    )
}

fn text(s: &php_value::PhpString) -> &str {
    str::from_utf8(s.as_bytes()).unwrap()
}

#[rstest]
fn testMetadataForConfig() {
    let factory = factory(
        TemplateFinder {
            returns: Mutex::new(Vec::new()),
            calls: calls(),
        },
        config(&[("foo", "bar.html.twig")]),
        PhpArray::new(),
    );

    let metadata = factory.metadata_for(b"foo").unwrap();

    assert_eq!(text(&metadata.name().unwrap()), "foo");
    assert_eq!(text(&metadata.template().unwrap()), "bar.html.twig");
}

#[rstest]
fn testMetadataForResolveAlias() {
    let mut class_map = PhpArray::new();
    class_map.insert(Key::from("Foo\\Bar"), Value::from("bar"));
    let factory = factory(
        TemplateFinder {
            returns: Mutex::new(Vec::new()),
            calls: calls(),
        },
        config(&[("bar", "bar.html.twig"), ("foo", "foo.html.twig")]),
        class_map,
    );

    let metadata = factory.metadata_for(b"Foo\\Bar").unwrap();

    assert_eq!(text(&metadata.name().unwrap()), "bar");
    assert_eq!(text(&metadata.template().unwrap()), "bar.html.twig");
}

#[rstest]
fn testMetadataForReuseAnonymousConfig() {
    let calls = calls();
    let factory = factory(
        TemplateFinder {
            returns: Mutex::new(vec!["foo.html.twig", "bar.html.twig", "bar.html.twig"]),
            calls,
        },
        PhpArray::new(),
        PhpArray::new(),
    );

    for _ in 0..3 {
        let metadata = factory.metadata_for(b"foo").unwrap();
        assert_eq!(text(&metadata.name().unwrap()), "foo");
        assert_eq!(text(&metadata.template().unwrap()), "foo.html.twig");
    }

    // expects($this->atLeastOnce())->with('foo')
    let calls = calls.lock().unwrap().clone();
    assert_ne!(calls, Vec::<Vec<u8>>::new());
    assert!(calls.iter().all(|name| name == b"foo"));
}

fn listener() -> Listener {
    Listener::Closure(Closure::new(|_, _, _| Ok(())))
}

/// `[PreMountEvent::class => ['live', [], 1]]`.
fn live_scope() -> PhpArray {
    php_array![PreMountEvent::CLASS => php_array!["live", PhpArray::new(), 1]]
}

fn foo_metadata() -> ComponentMetadata {
    ComponentMetadata::new(php_array!["key" => "foo", "template" => "foo.html.twig"])
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test and the factory share the dispatcher"
)]
fn testAListenerAddedAtRuntimeBringsBackTheEventsOfTheComponentsOutOfTheScope() {
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_listener(PreMountEvent::CLASS, listener(), 0)
        .unwrap();
    let factory = Factory {
        dispatcher: Box::new(Arc::clone(&dispatcher)),
        ..Factory::default()
    }
    .create()
    .with_listener_scopes(live_scope());
    let metadata = foo_metadata();
    let has_listeners = || {
        factory
            .has_listeners_for(
                PreMountEvent::CLASS,
                ListenerSubject::Metadata(&metadata),
                &PhpArray::new(),
            )
            .unwrap()
    };

    let before_adding_a_listener = has_listeners();
    dispatcher
        .add_listener(PreMountEvent::CLASS, listener(), 0)
        .unwrap();
    let after_adding_a_listener = has_listeners();

    assert!(!before_adding_a_listener);
    assert!(after_adding_a_listener);
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the test and the factory share the dispatcher"
)]
fn testCheckingTheListenersOfAComponentOutOfTheirScopeDoesNotThawACompiledDispatcher() {
    let mut listeners = ListenerMap::new();
    listeners.add_listener(PreMountEvent::CLASS, listener(), 0);
    let dispatcher = Arc::new(CompiledEventDispatcher::new(listeners));
    let factory = Factory {
        dispatcher: Box::new(Arc::clone(&dispatcher)),
        ..Factory::default()
    }
    .create()
    .with_listener_scopes(live_scope())
    .without_runtime_listeners();

    let has_listeners = factory
        .has_listeners_for(
            PreMountEvent::CLASS,
            ListenerSubject::Metadata(&foo_metadata()),
            &PhpArray::new(),
        )
        .unwrap();

    assert!(!has_listeners);
    assert!(!dispatcher.is_thawed());
}

/// `strtoupper($value)`.
fn upper(value: &Value) -> Value {
    Value::from(
        value
            .to_php_string()
            .unwrap()
            .to_string_lossy()
            .to_uppercase()
            .as_str(),
    )
}

/// `++$this->calls;`.
fn count_call(component: &Fixture) {
    let Value::Int(calls) = component.get("calls") else {
        panic!("not an int");
    };
    component.set("calls", Value::Int(calls + 1));
}

/// `$this->count = $value`, for a string that is not a number.
fn not_an_int() -> Thrown {
    Thrown::new(
        "TypeError",
        "Cannot assign string to property class@anonymous::$count of type int",
        0,
    )
}

/// `$this->mounted = [...]` with the arguments of `mount()`.
#[expect(clippy::unnecessary_wraps, reason = "the signature of a method's body")]
fn mounted(component: &Fixture, arguments: &[Value]) -> Result<Value, Thrown> {
    component.set(
        "mounted",
        Value::Array(PhpArray::list(arguments.iter().cloned())),
    );
    Ok(Value::Null)
}

static TITLE: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0title").property(
                PropertyInfo::new("title")
                    .typed("string")
                    .default_value(Value::from("")),
            ),
        )
    }),
    bodies: &[],
    init: no_init,
};

static TITLE_SETTER: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0setter")
                .property(
                    PropertyInfo::new("title")
                        .typed("string")
                        .default_value(Value::from("")),
                )
                .method(
                    MethodInfo::new("setTitle")
                        .parameter(ParameterInfo::new("title").typed("string")),
                ),
        )
    }),
    bodies: &[("setTitle", |o, a| {
        o.set("title", upper(&arg(a, 0)));
        Ok(Value::Null)
    })],
    init: no_init,
};

static SNAKE_CASE: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0snake")
                .property(
                    PropertyInfo::new("first_name")
                        .typed("string")
                        .default_value(Value::from("")),
                )
                .method(
                    MethodInfo::new("setFirstName")
                        .parameter(ParameterInfo::new("firstName").typed("string")),
                ),
        )
    }),
    bodies: &[("setFirstName", |o, a| {
        o.set("first_name", upper(&arg(a, 0)));
        Ok(Value::Null)
    })],
    init: no_init,
};

static NAMED_METHOD: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0named")
                .property(
                    PropertyInfo::new("title")
                        .typed("string")
                        .default_value(Value::from("")),
                )
                .method(
                    MethodInfo::new("title").parameter(ParameterInfo::new("title").typed("string")),
                ),
        )
    }),
    bodies: &[("title", |o, a| {
        o.set("title", upper(&arg(a, 0)));
        Ok(Value::Null)
    })],
    init: no_init,
};

static WITH_ACCESSORS: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0accessors")
                .property(
                    PropertyInfo::new("title")
                        .typed("string")
                        .default_value(Value::from("")),
                )
                .method(
                    MethodInfo::new("changeTitle")
                        .parameter(ParameterInfo::new("title").typed("string")),
                ),
        )
    }),
    bodies: &[("changeTitle", |o, a| {
        o.set("title", upper(&arg(a, 0)));
        Ok(Value::Null)
    })],
    init: no_init,
};

static MAGIC_SETTER: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0magic")
                .property(
                    PropertyInfo::new("calls")
                        .typed("int")
                        .default_value(Value::Int(0)),
                )
                .property(PropertyInfo::new("count").typed("int"))
                .method(
                    MethodInfo::new("__set")
                        .parameter(ParameterInfo::new("name").typed("string"))
                        .parameter(ParameterInfo::new("value").typed("mixed")),
                ),
        )
    }),
    bodies: &[("__set", |o, _| {
        count_call(o);
        Err(not_an_int())
    })],
    init: |o| o.unset("count"),
};

static ADDER: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0adder")
                .property(
                    PropertyInfo::new("tags")
                        .typed("array")
                        .default_value(Value::Array(php_array!["old"])),
                )
                .method(
                    MethodInfo::new("addTag").parameter(ParameterInfo::new("tag").typed("string")),
                )
                .method(
                    MethodInfo::new("removeTag")
                        .parameter(ParameterInfo::new("tag").typed("string")),
                ),
        )
    }),
    bodies: &[
        ("addTag", |o, a| {
            let Value::Array(mut tags) = o.get("tags") else {
                panic!("not an array");
            };
            tags.push(upper(&arg(a, 0))).unwrap();
            o.set("tags", Value::Array(tags));
            Ok(Value::Null)
        }),
        ("removeTag", |o, a| {
            let Value::Array(tags) = o.get("tags") else {
                panic!("not an array");
            };
            let kept = tags.values().filter(|tag| **tag != arg(a, 0)).cloned();
            o.set("tags", Value::Array(PhpArray::list(kept)));
            Ok(Value::Null)
        }),
    ],
    init: no_init,
};

static ADDER_OR_SCALAR: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0adder_or_scalar")
                .property(
                    PropertyInfo::new("tags")
                        .typed("array|string")
                        .default_value(Value::Array(PhpArray::new())),
                )
                .method(
                    MethodInfo::new("addTag").parameter(ParameterInfo::new("tag").typed("string")),
                )
                .method(
                    MethodInfo::new("removeTag")
                        .parameter(ParameterInfo::new("tag").typed("string")),
                ),
        )
    }),
    bodies: &[
        ("addTag", |o, a| {
            let Value::Array(mut tags) = o.get("tags") else {
                panic!("not an array");
            };
            tags.push(upper(&arg(a, 0))).unwrap();
            o.set("tags", Value::Array(tags));
            Ok(Value::Null)
        }),
        ("removeTag", |_, _| Ok(Value::Null)),
    ],
    init: no_init,
};

static COUNT: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0count").property(
                PropertyInfo::new("count")
                    .typed("int")
                    .default_value(Value::Int(0)),
            ),
        )
    }),
    bodies: &[],
    init: no_init,
};

static DATE: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0date").property(
                PropertyInfo::new("date")
                    .typed("?\\DateTimeImmutable")
                    .default_value(Value::Null),
            ),
        )
    }),
    bodies: &[],
    init: no_init,
};

static SET_HOOK: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0hook")
                .property(
                    PropertyInfo::new("calls")
                        .typed("int")
                        .default_value(Value::Int(0)),
                )
                .property(
                    PropertyInfo::new("count")
                        .typed("int")
                        .default_value(Value::Int(0))
                        .hooks(Hooks::Set),
                ),
        )
    }),
    bodies: &[("$count::set", |o, _| {
        count_call(o);
        Err(not_an_int())
    })],
    init: no_init,
};

static MOUNT_PARAMETERS: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0mount_parameters").method(
                MethodInfo::new("mount")
                    .parameter(ParameterInfo::new("required").typed("string"))
                    .parameter(
                        ParameterInfo::new("optional")
                            .typed("int")
                            .optional(Value::Int(1)),
                    ),
            ),
        )
    }),
    bodies: &[],
    init: no_init,
};

static MOUNTED: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0mounted")
                .property(
                    PropertyInfo::new("mounted")
                        .typed("array")
                        .default_value(Value::Array(PhpArray::new())),
                )
                .method(
                    MethodInfo::new("mount")
                        .parameter(ParameterInfo::new("required").typed("string"))
                        .parameter(
                            ParameterInfo::new("optional")
                                .typed("int")
                                .optional(Value::Int(1)),
                        ),
                ),
        )
    }),
    bodies: &[("mount", mounted)],
    init: no_init,
};

static DESCRIBED: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(ClassInfo::new("class@anonymous\0described").method(
            MethodInfo::new("mount").parameter(ParameterInfo::new("title").typed("string")),
        ))
    }),
    bodies: &[],
    init: no_init,
};

static MOUNTED_COUNT: Spec = Spec {
    class: LazyLock::new(|| {
        ComponentClass::new(
            ClassInfo::new("class@anonymous\0mounted_count")
                .property(
                    PropertyInfo::new("mounted")
                        .typed("array")
                        .default_value(Value::Array(PhpArray::new())),
                )
                .method(
                    MethodInfo::new("mount")
                        .parameter(ParameterInfo::new("count").typed("int"))
                        .parameter(
                            ParameterInfo::new("label")
                                .typed("string")
                                .optional(Value::from("none")),
                        ),
                ),
        )
    }),
    bodies: &[("mount", mounted)],
    init: no_init,
};

/// `createMetadata($component)`.
fn create_metadata(component: &'static Spec) -> ComponentMetadata {
    let mut service = TaggedComponent::autoconfigured((*component.class).clone());
    "foo".clone_into(&mut service.id);
    service.tags = vec![php_array!["key" => "foo", "template" => "foo.html.twig"]];
    let registry = twig_component_pass::process(&[service], &PhpArray::new()).unwrap();
    match registry.config.get(&Key::from("foo")) {
        Some(Value::Array(config)) => ComponentMetadata::new(config.clone()),
        other => panic!("{other:?}"),
    }
}

/// `mountWithAccessor($component, $data)`: the component.
fn mount_with_accessor(component: &'static Spec, data: PhpArray) -> Result<Object, Error> {
    let object = component.create();
    Factory::default().create().mount_from_object(
        object.clone(),
        data,
        &create_metadata(component),
    )?;
    Ok(object)
}

#[test]
fn testMountPrefersASetterOverAPublicProperty() {
    let component = mount_with_accessor(&TITLE_SETTER, php_array!["title" => "Hello"]).unwrap();

    assert_eq!(Some(Value::from("HELLO")), component.property(b"title"));
}

#[test]
fn testMountPrefersASetterOverASnakeCasePublicProperty() {
    let component = mount_with_accessor(&SNAKE_CASE, php_array!["first_name" => "Hello"]).unwrap();

    assert_eq!(
        Some(Value::from("HELLO")),
        component.property(b"first_name")
    );
}

#[test]
fn testMountPrefersAMethodNamedAfterAPublicProperty() {
    let component = mount_with_accessor(&NAMED_METHOD, php_array!["title" => "Hello"]).unwrap();

    assert_eq!(Some(Value::from("HELLO")), component.property(b"title"));
}

#[test]
fn testMountPrefersTheSetterOfTheWithAccessorsAttribute() {
    class_table::declare_with_source(
        WITH_ACCESSORS.class.info.clone(),
        ClassKind::Class,
        ClassSource {
            property_attributes: vec![(
                "title".to_owned(),
                AttributeSource {
                    name: WithAccessors::CLASS.to_owned(),
                    arguments: php_array!["setter" => "changeTitle"],
                },
            )],
            ..ClassSource::default()
        },
    );

    let component = mount_with_accessor(&WITH_ACCESSORS, php_array!["title" => "Hello"]).unwrap();

    assert_eq!(Some(Value::from("HELLO")), component.property(b"title"));
}

/// The hook of PHP's class takes a string too. Here a hook gets values of
/// the type of its property only, so the value is a number.
#[rstest]
#[case::testMountRunsTheMagicSetterOnceWhenItFails(&MAGIC_SETTER, "many")]
#[case::testMountRunsTheSetHookOfAPropertyOnceWhenItFails(&SET_HOOK, "5")]
fn testMountRunsAFailingSetterOnce(#[case] component: &'static Spec, #[case] count: &str) {
    let object = component.create();

    let e = Factory::default()
        .create()
        .mount_from_object(
            object.clone(),
            php_array!["count" => count],
            &create_metadata(component),
        )
        .unwrap_err();

    // \TypeError|InvalidTypeException
    assert!(["TypeError", INVALID_TYPE_EXCEPTION].contains(&e.class()));
    assert_eq!(Some(Value::Int(1)), object.property(b"calls"));
}

#[test]
fn testMountUsesTheAdderAndRemoverForAnIterableValue() {
    let component =
        mount_with_accessor(&ADDER, php_array!["tags" => php_array!["a", "b"]]).unwrap();

    assert_eq!(
        Some(Value::Array(php_array!["A", "B"])),
        component.property(b"tags")
    );
}

const INVALID_TYPE_EXCEPTION: &str =
    "Symfony\\Component\\PropertyAccess\\Exception\\InvalidTypeException";

#[test]
fn testMountThrowsTheInvalidTypeExceptionOfThePropertyAccessor() {
    let e = mount_with_accessor(&COUNT, php_array!["count" => "many"]).unwrap_err();

    assert_eq!(INVALID_TYPE_EXCEPTION, e.class());
    assert_eq!(
        "Expected argument of type \"int\", \"string\" given at property path \"count\".",
        String::from_utf8_lossy(e.message())
    );
}

#[test]
fn testMountConvertsADateTimeForADateTimeImmutableProperty() {
    let date = date_create::date_create(b"2024-01-02 03:04:05", None)
        .unwrap()
        .unwrap();

    let component =
        mount_with_accessor(&DATE, php_array!["date" => DateTime::object(date.clone())]).unwrap();

    match component.property(b"date") {
        Some(Value::Object(converted)) => {
            assert_eq!("DateTimeImmutable", converted.class());
            assert_eq!(Some(&date), converted.downcast_ref::<DateTimeImmutable>());
        }
        other => panic!("{other:?}"),
    }
}

/// `createMock(PropertyAccessorInterface::class)`: all is writable, and
/// it keeps the values `setValue()` got.
struct DecoratedAccessor(&'static Mutex<Vec<(String, Value)>>);

impl PropertyAccessorInterface for DecoratedAccessor {
    fn set_value(
        &self,
        _: &mut Value,
        property_path: PathArg<'_>,
        value: Value,
    ) -> Result<(), AccessError> {
        let PathArg::String(path) = property_path else {
            panic!("not a string");
        };
        self.0.lock().unwrap().push((path.to_owned(), value));
        Ok(())
    }

    fn get_value(&self, _: &Value, _: PathArg<'_>) -> Result<Value, AccessError> {
        Ok(Value::Null)
    }

    fn is_writable(&self, _: &Value, _: PathArg<'_>) -> Result<bool, AccessError> {
        Ok(true)
    }

    fn is_readable(&self, _: &Value, _: PathArg<'_>) -> Result<bool, AccessError> {
        Ok(false)
    }
}

#[test]
fn testMountWritesThroughADecoratedPropertyAccessor() {
    let written: &'static Mutex<Vec<(String, Value)>> = Box::leak(Box::default());
    let component = TITLE.create();

    Factory {
        accessor: Box::new(DecoratedAccessor(written)),
        ..Factory::default()
    }
    .create()
    .mount_from_object(
        component,
        php_array!["title" => "Hello"],
        &create_metadata(&TITLE),
    )
    .unwrap();

    assert_eq!(
        vec![("title".to_owned(), Value::from("Hello"))],
        *written.lock().unwrap()
    );
}

#[test]
fn testMountWritesThroughThePropertyAccessorForAnotherClassThanTheOneOfTheMetadata() {
    let component = TITLE_SETTER.create();

    Factory::default()
        .create()
        .mount_from_object(
            component.clone(),
            php_array!["title" => "Hello"],
            &create_metadata(&TITLE),
        )
        .unwrap();

    assert_eq!(Some(Value::from("HELLO")), component.property(b"title"));
}

#[test]
fn testMountWritesAPropertyWithAnIterableThenWithAScalar() {
    let component = ADDER_OR_SCALAR.create();
    let factory = Factory::default().create();
    let metadata = create_metadata(&ADDER_OR_SCALAR);

    factory
        .mount_from_object(
            component.clone(),
            php_array!["tags" => php_array!["a"]],
            &metadata,
        )
        .unwrap();
    assert_eq!(
        Some(Value::Array(php_array!["A"])),
        component.property(b"tags")
    );

    factory
        .mount_from_object(component.clone(), php_array!["tags" => "b"], &metadata)
        .unwrap();
    assert_eq!(Some(Value::from("b")), component.property(b"tags"));
}

#[test]
fn testThePassListsTheParametersOfTheMountMethod() {
    assert_eq!(
        Some(php_array!["required" => false, "optional" => true]),
        create_metadata(&MOUNT_PARAMETERS).mount_parameters()
    );
}

/// `$component->mounted`.
fn mounted_with(component: &Object) -> Value {
    component.property(b"mounted").unwrap()
}

#[test]
fn testMountReadsTheParametersOfAComponentTheMetadataDoesNotDescribe() {
    let component = MOUNTED.create();
    let metadata = ComponentMetadata::new(php_array![
        "key" => "foo",
        "class" => component.class(),
        "service_id" => "foo",
        "mount" => php_array!["mount"],
    ]);
    let factory = Factory::default().create();

    factory
        .mount_from_object(component.clone(), php_array!["required" => "a"], &metadata)
        .unwrap();
    assert_eq!(Value::Array(php_array!["a", 1]), mounted_with(&component));

    factory
        .mount_from_object(
            component.clone(),
            php_array!["required" => "b", "optional" => 2],
            &metadata,
        )
        .unwrap();
    assert_eq!(Value::Array(php_array!["b", 2]), mounted_with(&component));
}

#[test]
fn testMountReadsTheParametersOfAnotherClassThanTheOneOfTheMetadata() {
    let component = MOUNTED_COUNT.create();

    let mounted = Factory::default()
        .create()
        .mount_from_object(
            component.clone(),
            php_array!["count" => 3, "title" => "kept"],
            &create_metadata(&DESCRIBED),
        )
        .unwrap();

    assert_eq!(
        Value::Array(php_array![3, "none"]),
        mounted_with(&component)
    );
    assert_eq!(
        Some(&Value::from("kept")),
        mounted.attributes().all().get(&Key::from("title"))
    );
}
