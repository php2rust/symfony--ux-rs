//! tests/Unit/ComponentFactoryTest.php: names and assertions are
//! PHPUnit's. The mocks are a template finder that returns the values
//! the test gives in turn, an empty container and the real accessor and
//! dispatcher (the mocks of PHP are never called).
//!
//! Upstream: symfony/ux-twig-component tests/Unit/ComponentFactoryTest.php

use std::str;
use std::sync::{Arc, Mutex};

use php_value::{Key, PhpArray, Value};
use psr_container::{ContainerInterface, Throwable};
use rstest::rstest;
use symfony_event_dispatcher::EventDispatcher;
use symfony_property_access::PropertyAccess;
use symfony_ux_twig_component::component_factory::ComponentFactory;
use symfony_ux_twig_component::component_template_finder_interface::ComponentTemplateFinderInterface;
use twig::Error;
use twig::runtime::escaper::EscaperRuntime;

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
