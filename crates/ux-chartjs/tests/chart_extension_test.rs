//! Port of tests/Twig/ChartExtensionTest.php.
//!
//! Upstream: symfony/ux-chartjs tests/Twig/ChartExtensionTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_framework_bundle::test::TestContainer;
use symfony_twig_bridge::service::ExtensionObject;
use symfony_ux_chartjs::model::chart::Chart;
use symfony_ux_chartjs::twig::chart_extension::ChartExtension;

use crate::test_kernel::{Use, kernel};

#[test]
fn testRenderChart() {
    let kernel = kernel(Use::Boot);
    kernel.boot().unwrap();
    let service_container = kernel
        .get_container()
        .unwrap()
        .get("test.service_container", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let container = TestContainer::from_value(&service_container).expect("test container");

    let builder = container
        .get("test.chartjs.builder", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    // $builder->createChart(Chart::TYPE_LINE)
    let chart = builder
        .as_object()
        .unwrap()
        .call_method("createChart", &[Value::from(Chart::TYPE_LINE)])
        .unwrap()
        .unwrap();
    let chart = chart.as_object().unwrap().downcast_ref::<Chart>().unwrap();
    chart.set_data(php_array![
        "labels" => PhpArray::list(
            ["January", "February", "March", "April", "May", "June", "July"].map(Value::from)
        ),
        "datasets" => PhpArray::list([Value::Array(php_array![
            "label" => "My First dataset",
            "backgroundColor" => "rgb(255, 99, 132)",
            "borderColor" => "rgb(255, 99, 132)",
            "data" => PhpArray::list([0, 10, 5, 2, 20, 30, 45].map(Value::Int)),
        ])]),
    ]);
    chart.set_options(php_array!["showLines" => false]);

    // Twig's lazy extensions: the container gives the lazy object.
    let extension = container
        .get("test.chartjs.twig_extension", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let extension = ExtensionObject::of(&initialize_lazy_object(&extension).unwrap())
        .unwrap()
        .extension()
        .unwrap();
    let extension = extension
        .as_any()
        .unwrap()
        .downcast_ref::<ChartExtension>()
        .unwrap();
    let rendered = extension
        .render_chart(
            chart,
            &php_array!["data-controller" => "mycontroller", "class" => "myclass"],
        )
        .unwrap();

    assert_eq!(
        "<canvas data-controller=\"mycontroller symfony--ux-chartjs--chart\" data-symfony--ux-chartjs--chart-view-value=\"{&quot;type&quot;:&quot;line&quot;,&quot;data&quot;:{&quot;labels&quot;:[&quot;January&quot;,&quot;February&quot;,&quot;March&quot;,&quot;April&quot;,&quot;May&quot;,&quot;June&quot;,&quot;July&quot;],&quot;datasets&quot;:[{&quot;label&quot;:&quot;My First dataset&quot;,&quot;backgroundColor&quot;:&quot;rgb(255, 99, 132)&quot;,&quot;borderColor&quot;:&quot;rgb(255, 99, 132)&quot;,&quot;data&quot;:[0,10,5,2,20,30,45]}]},&quot;options&quot;:{&quot;showLines&quot;:false}}\" class=\"myclass\"></canvas>",
        rendered.to_string_lossy()
    );
}
