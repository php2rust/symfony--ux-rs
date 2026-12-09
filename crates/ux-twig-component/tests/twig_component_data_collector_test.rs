//! tests/Unit/DataCollector/TwigComponentDataCollectorTest.php: names and
//! assertions are PHPUnit's. The mocked `Environment` is an environment
//! without templates (the collector only asks it for template paths).
//!
//! Upstream: symfony/ux-twig-component tests/Unit/DataCollector/TwigComponentDataCollectorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the collector shares the logger (Arc) and Twig's environment (Rc)"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::object::StdClass;
use php_value::value::new_object;
use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollectorInterface, LateDataCollectorInterface};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::data_collector::twig_component_data_collector::TwigComponentDataCollector;
use symfony_ux_twig_component::event::post_render_event::PostRenderEvent;
use symfony_ux_twig_component::event::pre_render_event::PreRenderEvent;
use symfony_ux_twig_component::event_listener::twig_component_logger_listener::TwigComponentLoggerListener;
use symfony_ux_twig_component::mounted_component::{
    ComponentAttributesHandle, MountedComponent, MountedComponentHandle,
};
use symfony_var_dumper::Data;
use twig::Environment;
use twig::runtime::escaper::EscaperRuntime;

fn twig() -> Rc<Environment> {
    Rc::new(Environment::new(Vec::new()).unwrap())
}

/// `count()` of an array or a `Data` (`assertEmpty`, `assertNotEmpty`).
fn count(value: &Value) -> i64 {
    match value {
        Value::Array(array) => i64::try_from(array.len()).unwrap(),
        value => Data::from_value(value).expect("iterable").count().unwrap(),
    }
}

/// `assertIsIterable()`.
fn is_iterable(value: &Value) -> bool {
    matches!(value, Value::Array(_)) || Data::from_value(value).is_some()
}

#[rstest]
fn testCollectDoesNothing() {
    let logger = Arc::new(TwigComponentLoggerListener::new());
    let mut data_collector = TwigComponentDataCollector::new(logger, twig(), true);

    assert!(
        data_collector
            .get_data()
            .identical(&Value::Array(PhpArray::new()))
    );

    data_collector.collect(&Request::default(), &Response::default(), None);
    assert!(
        data_collector
            .get_data()
            .identical(&Value::Array(PhpArray::new()))
    );
}

#[rstest]
fn testLateCollectWithNoCollectedData() {
    let logger = Arc::new(TwigComponentLoggerListener::new());
    let mut data_collector = TwigComponentDataCollector::new(logger, twig(), true);

    data_collector.late_collect();

    assert_eq!(0, data_collector.get_component_count());
    assert!(is_iterable(&data_collector.get_components()));
    assert_eq!(0, count(&data_collector.get_components()));

    assert_eq!(0, data_collector.get_render_count());
    assert!(is_iterable(&data_collector.get_renders()));
    assert_eq!(0, count(&data_collector.get_renders()));

    assert!((data_collector.get_render_time() - 0.0).abs() < f64::EPSILON);
}

#[rstest]
#[case::with_data_set_0(true)]
#[case::with_data_set_1(false)]
fn testLateCollectWithCollectedData(#[case] collect_components: bool) {
    let logger = Arc::new(TwigComponentLoggerListener::new());
    let mut data_collector =
        TwigComponentDataCollector::new(Arc::clone(&logger), twig(), collect_components);

    // Trigger some events to be logged
    let mounted: MountedComponentHandle = MountedComponentHandle::new(MountedComponent::new(
        "foo",
        new_object(StdClass::default()),
        ComponentAttributesHandle::new(ComponentAttributes::new(
            PhpArray::new(),
            EscaperRuntime::new(b"UTF-8"),
        )),
        Some(PhpArray::new()),
        PhpArray::new(),
    ));
    let event_a = PreRenderEvent::new(
        mounted.clone(),
        ComponentMetadata::new(php_array!["key" => "foo", "template" => "bar"]),
        PhpArray::new(),
    )
    .unwrap();
    logger.on_pre_render(&event_a);
    let event_b = PostRenderEvent::new(mounted);
    logger.on_post_render(&event_b);

    data_collector.late_collect();

    assert_eq!(1, data_collector.get_component_count());
    assert!(is_iterable(&data_collector.get_components()));
    assert_ne!(0, count(&data_collector.get_components()));

    assert_eq!(1, data_collector.get_render_count());
    assert!(is_iterable(&data_collector.get_renders()));
    assert_ne!(0, count(&data_collector.get_renders()));

    let renders = data_collector.get_renders();
    for (_, render) in Data::from_value(&renders).unwrap().get_iterator().unwrap() {
        let component = Data::from_value(&render)
            .unwrap()
            .get(&Key::from("component"));
        if collect_components {
            assert!(!component.is_null());
        } else {
            assert!(component.is_null());
        }
    }

    assert!(data_collector.get_render_time() > 0.0);
}

#[rstest]
fn testReset() {
    let logger = Arc::new(TwigComponentLoggerListener::new());
    let mut data_collector = TwigComponentDataCollector::new(logger, twig(), true);

    data_collector.late_collect();
    assert!(
        !data_collector
            .get_data()
            .identical(&Value::Array(PhpArray::new()))
    );

    data_collector.reset();
    assert!(
        data_collector
            .get_data()
            .identical(&Value::Array(PhpArray::new()))
    );
}

#[rstest]
fn testGetName() {
    let logger = Arc::new(TwigComponentLoggerListener::new());
    let data_collector = TwigComponentDataCollector::new(logger, twig(), true);

    assert_eq!("twig_component", data_collector.get_name());
}
