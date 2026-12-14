//! Port of tests/Twig/ChartExtensionTest.php: the builder and the Twig
//! extension are the booted kernel's services; the test renders through
//! the extension that the `chartjs.twig_extension` service makes.
//!
//! Upstream: symfony/ux-chartjs tests/Twig/ChartExtensionTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::InvalidBehavior;
use symfony_framework_bundle::test::test_container::TestContainer;
use symfony_twig_bridge::service::ExtensionObject;
use symfony_ux_chartjs::builder::chart_builder::ChartBuilder;
use symfony_ux_chartjs::builder::chart_builder_interface::ChartBuilderInterface as _;
use symfony_ux_chartjs::model::chart::Chart;
use symfony_ux_chartjs::twig::chart_extension::ChartExtension;

use crate::test_kernel::{booted_kernel, one_at_a_time};

/// A list of strings.
fn strings(items: &[&str]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|s| Value::from(*s))))
}

/// A list of ints.
fn ints(items: &[i64]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|i| Value::Int(*i))))
}

#[rstest]
fn testRenderChart() {
    let _one = one_at_a_time();
    let kernel = booted_kernel("test", true).unwrap();
    kernel.boot().unwrap();
    let container = kernel
        .get_container()
        .unwrap()
        .get("test.service_container", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let container = TestContainer::from_value(&container).unwrap();

    let builder = container
        .get("test.chartjs.builder", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let builder = builder
        .as_object()
        .unwrap()
        .downcast_ref::<ChartBuilder>()
        .copied()
        .unwrap();

    let chart = builder.create_chart(Chart::TYPE_LINE.into());

    chart.set_data(php_array![
        "labels" => strings(&["January", "February", "March", "April", "May", "June", "July"]),
        "datasets" => Value::Array(PhpArray::list([Value::Array(php_array![
            "label" => "My First dataset",
            "backgroundColor" => "rgb(255, 99, 132)",
            "borderColor" => "rgb(255, 99, 132)",
            "data" => ints(&[0, 10, 5, 2, 20, 30, 45]),
        ])])),
    ]);

    chart.set_options(php_array!["showLines" => false]);

    let service = container
        .get("test.chartjs.twig_extension", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let extension = ExtensionObject::of(&service).unwrap().extension().unwrap();
    let extension = extension
        .as_any()
        .unwrap()
        .downcast_ref::<ChartExtension>()
        .unwrap();
    let rendered = extension
        .render_chart(
            &chart,
            &php_array!["data-controller" => "mycontroller", "class" => "myclass"],
        )
        .unwrap();

    assert_eq!(
        "<canvas data-controller=\"mycontroller symfony--ux-chartjs--chart\" data-symfony--ux-chartjs--chart-view-value=\"{&quot;type&quot;:&quot;line&quot;,&quot;data&quot;:{&quot;labels&quot;:[&quot;January&quot;,&quot;February&quot;,&quot;March&quot;,&quot;April&quot;,&quot;May&quot;,&quot;June&quot;,&quot;July&quot;],&quot;datasets&quot;:[{&quot;label&quot;:&quot;My First dataset&quot;,&quot;backgroundColor&quot;:&quot;rgb(255, 99, 132)&quot;,&quot;borderColor&quot;:&quot;rgb(255, 99, 132)&quot;,&quot;data&quot;:[0,10,5,2,20,30,45]}]},&quot;options&quot;:{&quot;showLines&quot;:false}}\" class=\"myclass\"></canvas>",
        rendered.to_string_lossy()
    );
}
