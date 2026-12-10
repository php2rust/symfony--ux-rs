//! tests/Integration/IconRendererTest.php: the renderer service of a
//! booted `TestKernel`.
//!
//! Upstream: symfony/ux-icons tests/Integration/IconRendererTest.php

use php_value::value::new_object;
use php_value::{Object, PhpArray, Value};
use rstest::rstest;
use symfony_cache::php_files_adapter::PhpFilesAdapterObject;
use symfony_cache_contracts::CacheInterface as _;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::services_resetter::ServicesResetter;
use symfony_ux_icons::dependency_injection::service_objects::{
    ICON_RENDERER, ICON_RENDERER_INTERFACE, IconRendererObject,
};
use symfony_ux_icons::icon::Icon;

use crate::test_kernel::{kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\Icons\\Tests\\Integration\\IconRendererTest";

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Value {
    let Value::Object(object) = object else {
        panic!("{method}() on {}", object.debug_type());
    };
    object
        .call_method(method, arguments)
        .expect("method")
        .expect("no exception")
}

fn object(value: &Value) -> &Object {
    let Value::Object(object) = value else {
        panic!("not an object: {}", value.debug_type());
    };
    object
}

#[rstest]
fn testIconRenderService() {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let has = test
        .with_test_container(|container| container.has(ICON_RENDERER_INTERFACE))
        .unwrap();
    assert!(has);
    test.tear_down().unwrap();
}

#[rstest]
fn testIconRendererAlias() {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let renderer = test
        .with_test_container(|container| {
            container.get(ICON_RENDERER_INTERFACE, InvalidBehavior::Exception)
        })
        .unwrap()
        .expect("renderer");
    assert!(object(&renderer).instance_of(ICON_RENDERER));
    assert!(
        object(&renderer)
            .downcast_ref::<IconRendererObject>()
            .is_some()
    );
    test.tear_down().unwrap();
}

#[rstest]
fn testIconRendererIsPrivate() {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let has = test
        .with_test_container(|container| container.has(ICON_RENDERER))
        .unwrap();
    assert!(!has);
    test.tear_down().unwrap();
}

#[rstest]
fn testIconsAreFetchedAgainAfterServicesReset() {
    let _one = one_at_a_time();
    let test = kernel_test_case(CLASS);
    let (renderer, cache, resetter) = test
        .with_test_container(|container| {
            let get = |id: &str| {
                container
                    .get(id, InvalidBehavior::Exception)
                    .map(Option::unwrap_or_default)
            };
            let renderer = get(ICON_RENDERER_INTERFACE)?;
            let cache = call(
                &get("cache.system_clearer")?,
                "getPool",
                &[Value::from(".ux_icons.cache")],
            );
            Ok((renderer, cache, get("services_resetter")?))
        })
        .unwrap();
    let pool = object(&cache)
        .downcast_ref::<PhpFilesAdapterObject>()
        .expect("PhpFilesAdapter")
        .0
        .clone();
    let put = |inner_svg: &str| {
        let icon = Value::Object(new_object(Icon::new(inner_svg, PhpArray::new())));
        pool.get(
            b"reset-test",
            &mut |_, _| Ok(icon.clone()),
            Some(f64::INFINITY),
            &mut PhpArray::new(),
        )
        .unwrap();
    };
    let render = || -> String {
        let svg = call(&renderer, "renderIcon", &[Value::from("reset-test")]);
        svg.to_php_string().unwrap().to_string_lossy().into_owned()
    };

    put("<path d=\"old\"/>");
    let old = render();
    put("<path d=\"new\"/>");
    object(&resetter)
        .downcast_ref::<ServicesResetter>()
        .expect("ServicesResetter")
        .reset()
        .unwrap();
    let new = render();
    pool.delete(b"reset-test").unwrap();

    assert!(old.contains("<path d=\"old\"/>"), "{old}");
    assert!(new.contains("<path d=\"new\"/>"), "{new}");
    test.tear_down().unwrap();
}
